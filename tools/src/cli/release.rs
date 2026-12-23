//! Local version/tag orchestration. GitHub Actions now owns generation and publication.
use super::{
    terminal::{self, paint, Tone},
    workspace,
};
use crate::{datasets::geography::Result, pipeline::export};
use std::{
    fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::Command,
};

pub fn run(args: impl Iterator<Item = String>) -> Result<()> {
    let mut bump = "patch".to_owned();
    let mut preview = false;
    let mut args = args;
    let mut requested_bundle = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "patch" | "minor" | "major" => bump = arg,
            "--preview" => preview = true,
            "--bundle" if requested_bundle.is_none() => {
                requested_bundle = args.next().map(PathBuf::from)
            }
            "-h" | "--help" => {
                println!(
                    "Usage: ./platform.sh release [patch|minor|major] [--preview] [--bundle PATH]"
                );
                return Ok(());
            }
            _ => return Err(io::Error::other(format!("Unknown argument {arg}")).into()),
        }
    }
    let refs = git(&["tag", "--list", "--sort=-version:refname"])?;
    let old = refs
        .lines()
        .find(|tag| terminal::validate_tag(tag).is_ok())
        .unwrap_or("v0.0.0");
    let tag = next_version(old, &bump)?;
    terminal::heading("Geo Catalog release");
    println!(
        "  {} -> {}",
        paint(Tone::Accent, old),
        paint(Tone::Success, &tag)
    );
    if preview {
        if let Some(bundle) = requested_bundle {
            super::ci::verify(&tag, &bundle)?;
        } else {
            let run = workspace::allocate("preview-release")?;
            let out = run.join("bundle");
            let source = workspace::sources();
            let stamp = fs::read_to_string(source.join("snapshot-date.txt")).ok();
            super::ci::prepare(
                &tag,
                &out,
                stamp.as_ref().map(|_| source.as_path()),
                stamp.as_deref().map(str::trim),
            )?;
            println!(
                "  {} Verified preview: {}",
                paint(Tone::Success, "[OK]"),
                out.display()
            );
        }
        println!(
            "  {} Preview only. No Git tags or release assets published.",
            paint(Tone::Accent, "[..]")
        );
        return Ok(());
    }
    if requested_bundle.is_some() {
        return Err(io::Error::other("--bundle is only for local --preview").into());
    }
    if !io::stdin().is_terminal() {
        return Err(io::Error::other("Tag publication requires a terminal confirmation").into());
    }
    if !git(&["status", "--porcelain"])?.trim().is_empty() {
        return Err(io::Error::other(
            "Commit current source changes before creating the release tag",
        )
        .into());
    }
    let branch = git(&["symbolic-ref", "--short", "HEAD"])?;
    let head = git(&["rev-parse", "HEAD"])?;
    let remote_branch = format!("refs/heads/{}", branch.trim());
    let remote = git(&["ls-remote", "origin", &remote_branch])?;
    if remote.split_whitespace().next() != Some(head.trim()) {
        return Err(
            io::Error::other("Push the reviewed source commit before creating the tag").into(),
        );
    }
    let tag_ref = format!("refs/tags/{tag}");
    if !git(&["ls-remote", "origin", &tag_ref])?.trim().is_empty() {
        return Err(
            io::Error::other("Release tag already exists; it will not be overwritten").into(),
        );
    }
    println!(
        "  {} Push annotated tag {tag}; GitHub Actions will generate, test and publish the release.",
        paint(Tone::Warning, "[!!]")
    );
    super::display::prompt(&paint(Tone::Warning, "  Continue? [y/N]"));
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    if !matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        println!("  {} Cancelled.", paint(Tone::Warning, "[--]"));
        return Ok(());
    }
    let annotation = format!("Release Geo Catalog {tag}");
    git(&["tag", "-a", &tag, "-m", &annotation])?;
    git(&["push", "origin", &tag_ref])?;
    println!(
        "  {} Tag {tag} pushed. Monitor GitHub Actions for the verified release.",
        paint(Tone::Success, "[OK]")
    );
    Ok(())
}

fn git(args: &[&str]) -> io::Result<String> {
    let output = Command::new("git").args(args).output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    String::from_utf8(output.stdout).map_err(io::Error::other)
}
fn err(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
}

pub(crate) fn public_assets(path: &Path, tag: &str) -> Result<Vec<PathBuf>> {
    let files = export::release_files(path, tag, true)?;
    let mut expected = std::collections::BTreeSet::from([
        "VERSION",
        "manifest.json",
        "worlds.json",
        "continents.json",
        "countries.json",
        "regions.json",
        "cities.json",
        "languages.json",
        "label_locales.json",
        "postgresql.sql",
        "sqlite.sql",
        "mysql.sql",
        "census-countries.json",
    ]);
    if !tag.starts_with("v0.1.") && !tag.starts_with("v0.0.") {
        expected.extend([
            "currencies.json",
            "territory_currencies.json",
            "LICENSE-UNICODE.txt",
        ]);
    }
    if crate::datasets::domains::required(tag) {
        expected.insert("domain_extensions.json");
        expected.insert("domain_registrars.json");
        expected.insert("domain_provider_directories.json");
    }
    if crate::datasets::territory_languages::required(tag) {
        for name in ["postgresql.sql", "mysql.sql", "sqlite.sql"] {
            expected.remove(name);
        }
        expected.extend([
            "postgresql.sql.gz",
            "mysql.sql.gz",
            "sqlite.sql.gz",
            "SHA256SUMS",
        ]);
        expected.insert("territory_languages.json");
        expected.insert("providers.json");
        expected.insert("providers.schema.json");
        expected.extend([
            "plural_schemas.json",
            "language_plural_schemas.json",
            "language_grammar_features.json",
            "language_statuses.json",
        ]);
    }
    for file in &files {
        let name = file
            .file_name()
            .and_then(|x| x.to_str())
            .ok_or_else(|| err("Invalid release filename"))?;
        if !expected.remove(name) || !fs::symlink_metadata(file)?.file_type().is_file() {
            return Err(err(format!("Unexpected release asset: {name}")).into());
        }
    }
    if !expected.is_empty() {
        return Err(err(format!("Missing release assets: {expected:?}")).into());
    }
    Ok(files)
}

fn next_version(current: &str, bump: &str) -> io::Result<String> {
    terminal::validate_tag(current)?;
    let mut parts = current[1..]
        .split('.')
        .map(str::parse::<u64>)
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|_| err("Version outside supported range"))?;
    let i = match bump {
        "major" => 0,
        "minor" => 1,
        "patch" => 2,
        _ => return Err(err("Choose patch, minor or major")),
    };
    parts[i] = parts[i]
        .checked_add(1)
        .ok_or_else(|| err("Version number overflow"))?;
    parts[i + 1..].fill(0);
    Ok(format!("v{}.{}.{}", parts[0], parts[1], parts[2]))
}

#[cfg(test)]
mod tests {
    use super::next_version;
    #[test]
    fn version_increments_and_resets_lower_parts() {
        assert_eq!(next_version("v3.17.21", "patch").unwrap(), "v3.17.22");
        assert_eq!(next_version("v3.17.21", "minor").unwrap(), "v3.18.0");
        assert_eq!(next_version("v3.17.21", "major").unwrap(), "v4.0.0");
        assert!(next_version("v3.17.21", "v9.0.0").is_err());
    }
}
