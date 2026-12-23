use crate::cli::display::{console_eprintln as eprintln, console_println as println};
mod cli;
mod datasets;
mod pipeline;

use cli::{preview, release, terminal};
use datasets::{
    census::{calendar, index},
    geography::{Catalog, Result},
};
use pipeline::{export, quality};
use std::{collections::BTreeMap, env, io, path::PathBuf, process::ExitCode};

const HELP: &str = "Geo Catalog\n\
  ./platform.sh export --source sources --snapshot YYYY-MM-DD --tag v0.1.0 [--langs en,fr,ar,es,he] [--strict]\n\
  ./platform.sh release [patch|minor|major] [--preview]\n\
Publication uses only Git.";

fn main() -> ExitCode {
    let release_flow = env::args().nth(1).as_deref() == Some("release-flow");
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if release_flow {
                eprintln!("    {error}");
                eprintln!(
                    "{}",
                    terminal::paint(terminal::Tone::Warning, "[FAIL] Geo Catalog release")
                );
            } else {
                eprintln!("Geo Catalog: {error}");
            }
            ExitCode::FAILURE
        }
    }
}
fn run() -> Result<()> {
    let mut args = env::args().skip(1).peekable();
    let op = args.next().unwrap_or_default();
    if matches!(op.as_str(), "" | "help" | "--help" | "-h") {
        println!("{HELP}");
        return Ok(());
    }
    if op == "providers" {
        let tag = args.next();
        if args.next().is_some() {
            return Err(io::Error::other("Usage: providers [published-tag]").into());
        }
        return crate::datasets::providers::run(tag.as_deref());
    }
    if op == "ci-export" {
        return cli::ci::run(args);
    }
    if op == "release-flow" {
        return release::run(args);
    }
    if matches!(args.peek().map(String::as_str), Some("--help" | "-h")) {
        println!("{HELP}");
        return Ok(());
    }
    if op == "calendar" {
        return calendar::run(args);
    }
    if matches!(op.as_str(), "quick-export" | "quick-release") && args.peek().is_none() {
        return preview::run(op == "quick-release");
    }
    let mut options = BTreeMap::new();
    let mut strict = false;
    while let Some(flag) = args.next() {
        if flag == "--strict" && matches!(op.as_str(), "export" | "release") {
            strict = true;
            continue;
        }
        if !matches!(
            flag.as_str(),
            "--tag" | "--out" | "--source" | "--snapshot" | "--langs" | "--profile"
        ) {
            return Err(io::Error::other(format!("Unknown option {flag}")).into());
        }
        let val = args
            .next()
            .filter(|s| !s.starts_with("--"))
            .ok_or_else(|| io::Error::other(format!("Missing value for {flag}")))?;
        if options.insert(flag.clone(), val).is_some() {
            return Err(io::Error::other(format!("Duplicate option {flag}")).into());
        }
    }
    let need = |key: &str| {
        options
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| io::Error::other(format!("Expected {key}")))
    };
    let profile = options.get("--profile").map(String::as_str);
    if profile.is_some() && (profile != Some("tbr") || !strict || op != "release") {
        return Err(io::Error::other("Use --profile tbr only with release --strict").into());
    }
    let tag = need("--tag")?;
    terminal::validate_tag(tag)?;
    let out = PathBuf::from(options.get("--out").map(String::as_str).unwrap_or("dist"));
    match op.as_str() {
        "export" => {
            let stamp = need("--snapshot")?;
            validate_snapshot(stamp)?;
            let source = PathBuf::from(need("--source")?);
            let mut locales: Vec<_> = options
                .get("--langs")
                .map(String::as_str)
                .unwrap_or("en,fr,ar,es,he")
                .split(',')
                .map(str::to_owned)
                .collect();
            if !locales
                .iter()
                .all(|v| (2..=3).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_lowercase()))
            {
                return Err(
                    io::Error::other("Expected comma-separated base language codes").into(),
                );
            }
            locales.sort_unstable();
            locales.dedup();
            terminal::heading("Catalogue export");
            println!(
                "  Version  {tag}\n  Source   {}\n  Output   {}",
                source.display(),
                out.display()
            );
            let catalog = Catalog::read(&source, &locales)?;
            if strict {
                quality::export(&catalog, &locales)?;
            }
            export::export(
                catalog,
                &source,
                &out,
                &locales,
                stamp,
                tag,
                Some(&index::data_file("census-countries.json")),
            )?;
            println!("[OK]  Export complete");
        }
        "release" => {
            let flat = out.join("VERSION").exists() || out.join("manifest.json").exists();
            let bundle = if flat { out.clone() } else { out.join(tag) };
            let files = export::release_files(&bundle, tag, flat)?;
            if strict {
                if profile == Some("tbr") {
                    quality::recruitment(&bundle)?;
                } else {
                    quality::release(&bundle)?;
                }
            }
            terminal::heading("Release assets");
            println!("  Version  {tag}");
            for file in &files {
                println!("  - {}", file.display());
            }
            println!("Preview only: no tag or release was published.");
        }
        _ => return Err(io::Error::other(HELP).into()),
    }
    Ok(())
}

/// The snapshot date is metadata from the upstream extract, not the run date.
fn validate_snapshot(stamp: &str) -> io::Result<()> {
    if stamp.len() != 10
        || !stamp.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 4 | 7) {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
    {
        return Err(io::Error::other("Expected snapshot date YYYY-MM-DD"));
    }
    Ok(())
}
