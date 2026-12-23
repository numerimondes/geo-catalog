//! Noninteractive release preparation. The same validation runs locally and
//! inside GitHub Actions, without committing generated files.
use super::{terminal, workspace};
use crate::{
    datasets::{
        census::index,
        geography::{Catalog, Result},
    },
    pipeline::{export, freshness, outputs, quality},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

pub fn prepare(
    tag: &str,
    out: &Path,
    local_source: Option<&Path>,
    snapshot: Option<&str>,
) -> Result<()> {
    terminal::validate_tag(tag)?;
    if !crate::datasets::territory_languages::required(tag) {
        return Err(io::Error::other("Release assets are available beginning with v0.2.2").into());
    }
    terminal::heading("Generate release bundle");
    let locales = ["ar", "en", "es", "fr", "he"].map(str::to_owned);
    let run = workspace::allocate("ci")?;
    let result = (|| -> Result<()> {
        println!("  [1/4] Prepare and verify source data");
        let fetched = run.join("sources");
        let date;
        let source = if let Some(source) = local_source {
            source
        } else {
            freshness::refresh(&run.join("empty"), &fetched, &locales, tag)?;
            &fetched
        };
        let stamp = if let Some(snapshot) = snapshot {
            snapshot
        } else {
            date = String::from_utf8(
                Command::new("date")
                    .args(["-u", "+%Y-%m-%d"])
                    .output()?
                    .stdout,
            )?;
            date.trim()
        };
        crate::validate_snapshot(stamp)?;
        println!("  [2/4] Load source catalog");
        let catalogue = Catalog::read(source, &locales)?;
        println!("  [3/4] Generate and compress release artifacts");
        export::export(
            catalogue,
            source,
            out,
            &locales,
            stamp,
            tag,
            Some(&index::data_file("census-countries.json")),
        )?;
        println!("  [4/4] Validate generated release bundle");
        verify(tag, out)?;
        println!("  Export complete: 4/4 steps.");
        Ok(())
    })();
    if result.is_ok() {
        fs::remove_dir_all(run)?;
    }
    result
}

pub fn verify(tag: &str, out: &Path) -> Result<()> {
    terminal::validate_tag(tag)?;
    terminal::heading("Verify release bundle");
    let run = workspace::allocate("audit")?;
    let result = (|| -> Result<()> {
        println!("  [1/3] Check manifest, artifact completeness and SHA-256");
        outputs::verify_release_assets(out, tag)?;
        println!("  [2/3] Audit data quality");
        quality::recruitment_with_report(out, Some(&run))?;
        println!("  [3/3] Validate JSON and import all SQL engines");
        outputs::verify(out, &run, tag)?;
        println!("  Verification complete: 3/3 steps.");
        Ok(())
    })();
    if result.is_ok() {
        fs::remove_dir_all(run)?;
    }
    result
}

pub fn run(args: impl Iterator<Item = String>) -> Result<()> {
    let mut args = args;
    let mut tag = None;
    let mut out = None;
    let mut source = None;
    let mut snapshot = None;
    let mut verify_only = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--tag" if tag.is_none() => tag = args.next(),
            "--out" if out.is_none() => out = args.next().map(PathBuf::from),
            "--source" if source.is_none() => source = args.next().map(PathBuf::from),
            "--snapshot" if snapshot.is_none() => snapshot = args.next(),
            "--verify-only" if !verify_only => verify_only = true,
            _ => return Err(io::Error::other(format!("Unknown argument {arg}")).into()),
        }
    }
    let tag = tag.ok_or_else(|| io::Error::other("Expected --tag vX.Y.Z"))?;
    let out = out.ok_or_else(|| io::Error::other("Expected --out PATH"))?;
    if verify_only {
        if source.is_some() || snapshot.is_some() {
            return Err(io::Error::other("--verify-only does not fetch sources").into());
        }
        verify(&tag, &out)
    } else {
        if source.is_some() != snapshot.is_some() {
            return Err(
                io::Error::other("--source and --snapshot must be supplied together").into(),
            );
        }
        prepare(&tag, &out, source.as_deref(), snapshot.as_deref())
    }
}
