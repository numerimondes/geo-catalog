mod calendar;
mod catalog;
mod census_index;
mod currencies;
mod demo;
mod emit;
mod quality;
mod release;
mod telephony;
mod terminal;
mod workspace;
use catalog::{Catalog, Result};
use std::{
    collections::BTreeMap,
    env, io,
    path::PathBuf,
    process::{Command, ExitCode},
};

const HELP: &str = "Geo Catalog\n\
  ./platform.sh export --source sources --snapshot YYYY-MM-DD --tag v0.1.0 [--langs en,fr,ar,es,he] [--strict]\n\
  ./platform.sh release --tag v0.1.0 [--strict [--profile tbr]] [--publish [--yes | -i]]\n\
Release previews by default; --publish requires an existing remote tag. Both accept --out.";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Geo Catalog: {error}");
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
    if matches!(args.peek().map(String::as_str), Some("--help" | "-h")) {
        println!("{HELP}");
        return Ok(());
    }
    if op == "release-flow" {
        return release::run(args);
    }
    if op == "calendar" {
        return calendar::run(args);
    }
    if matches!(op.as_str(), "quick-export" | "quick-release") && args.peek().is_none() {
        return demo::run(op == "quick-release");
    }
    let mut options = BTreeMap::new();
    let mut publish = false;
    let mut strict = false;
    let mut yes = false;
    let mut interactive = false;
    while let Some(flag) = args.next() {
        if flag == "--strict" && matches!(op.as_str(), "export" | "release") {
            strict = true;
            continue;
        }
        if flag == "--publish" && op == "release" {
            publish = true;
            continue;
        }
        if matches!(flag.as_str(), "--interactive" | "-i") && op == "release" {
            interactive = true;
            continue;
        }
        if flag == "--yes" && op == "release" {
            yes = true;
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
            emit::export(
                catalog,
                &source,
                &out,
                &locales,
                stamp,
                tag,
                Some(&census_index::data_file("census-countries.json")),
            )?;
            println!("[OK]  Export complete");
        }
        "release" => {
            let flat = out.join("VERSION").exists() || out.join("manifest.json").exists();
            let bundle = if flat { out.clone() } else { out.join(tag) };
            let files = emit::release_files(&bundle, tag, flat)?;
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
                println!("  • {}", file.display());
            }
            if publish {
                if !terminal::confirm(
                    &format!("Publish these assets to existing remote tag {tag}?"),
                    yes,
                    interactive,
                )? {
                    println!("Cancelled: no release was published.");
                    return Ok(());
                }
                terminal::verify_publish_tag(tag, &bundle)?;
                let status = Command::new("gh")
                    .args(["release", "create", tag, "--verify-tag", "--title"])
                    .arg(format!("Geo Catalog {tag}"))
                    .args(["--notes", "Versioned reference datasets."])
                    .args(&files)
                    .status()?;
                if !status.success() {
                    return Err(io::Error::other("GitHub release creation failed").into());
                }
                println!("[OK]  Published {tag}");
            } else {
                println!("Preview only: no tag or release was published.");
            }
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
