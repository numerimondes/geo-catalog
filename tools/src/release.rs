//! Validate a complete export before publishing one annotated version.
use crate::{
    catalog::{Catalog, Result},
    census_index, emit, quality, terminal, workspace,
};
use std::{
    fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::Command,
};

const HELP: &str = "Usage: ./platform.sh release [patch|minor|major] [--preview] [--bundle PATH]\n\
Choose a version in a terminal. --preview leaves dist and Git untouched. --git-only skips GitHub assets.";

pub fn run(args: impl Iterator<Item = String>) -> Result<()> {
    let mut args = args.peekable();
    let (mut bump, mut input, mut preview, mut git_only) = (None, None, false, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "--preview" => preview = true,
            "--git-only" => git_only = true,
            "--bundle" if input.is_none() => {
                input = Some(PathBuf::from(
                    args.next().ok_or_else(|| err("Missing bundle path"))?,
                ))
            }
            "patch" | "minor" | "major" if bump.is_none() => bump = Some(arg),
            _ => return Err(err(format!("Unknown or duplicate option: {arg}")).into()),
        }
    }
    let tty = io::stdin().is_terminal() && io::stdout().is_terminal();
    if !tty && !preview {
        return Err(err(
            "Publication requires a terminal; use --preview to check without publishing",
        )
        .into());
    }
    let version = fs::read_to_string("dist/VERSION")?;
    let old = version.trim_end_matches('\n');
    if gid(&["show", "HEAD:dist/VERSION"])? != old {
        return Err(err("Commit the current dist/VERSION baseline before releasing").into());
    }
    let head = gid(&["rev-parse", "HEAD"])?;
    let branch = gid(&["symbolic-ref", "HEAD"])?;
    terminal::heading("Geo Catalog release");
    println!("  Current  {old}");
    for kind in ["patch", "minor", "major"] {
        println!("  {kind:<8} {}", next_version(old, kind)?);
    }
    let bump = match bump {
        Some(value) => value,
        None if tty => match ask("Release type", "patch")? {
            Some(value) => value,
            None => return cancelled(),
        },
        None => return Err(err("Choose patch, minor or major with --preview").into()),
    };
    let tag = next_version(old, &bump)?;
    let tag_ref = format!("refs/tags/{tag}");
    println!(
        "  Plan     {old} → {tag}\n  Branch   {} → origin",
        branch.trim_start_matches("refs/heads/")
    );
    let messages = if preview {
        None
    } else {
        clean_status()?;
        if !gid(&["tag", "--list", &tag])?.is_empty()
            || !gid(&["ls-remote", "--tags", "origin", &tag_ref])?.is_empty()
        {
            return Err(err(format!(
                "Tag {tag} already exists; it will not be overwritten"
            ))
            .into());
        }
        let default = format!("Release Geo Catalog {tag}");
        let Some(commit) = ask("Commit message", &default)? else {
            return cancelled();
        };
        let annotation = loop {
            match ask("Use the same message for the tag? (y/n)", "y")?.as_deref() {
                Some("y" | "yes") => break commit.clone(),
                Some("n" | "no") => match ask("Tag message", &default)? {
                    Some(value) => break value,
                    None => return cancelled(),
                },
                None => return cancelled(),
                _ => eprintln!("Answer y or n."),
            }
        };
        Some((commit, annotation))
    };
    let remote = if preview || git_only {
        None
    } else {
        let url = gid(&["remote", "get-url", "origin"])?;
        let path = [
            "https://github.com/",
            "git@github.com:",
            "ssh://git@github.com/",
        ]
        .iter()
        .find_map(|prefix| url.strip_prefix(prefix))
        .ok_or_else(|| err("Origin is not GitHub; use --git-only for a Git-only remote"))?;
        let repo = path.strip_suffix(".git").unwrap_or(path);
        if repo.split('/').count() != 2
            || !repo.split('/').all(|s| {
                !s.is_empty()
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            })
        {
            return Err(err("Invalid GitHub origin").into());
        }
        command("gh", &["auth", "status", "--hostname", "github.com"])?;
        Some(repo.to_owned())
    };
    let run = workspace::allocate("release-run")?;
    let staged = run.join("bundle");
    let outcome = (|| -> Result<bool> {
        if let Some(input) = input {
            let files = public_assets(&input, &tag)?;
            fs::create_dir(&staged)?;
            for file in files {
                fs::copy(
                    &file,
                    staged.join(file.file_name().ok_or_else(|| err("Invalid asset path"))?),
                )?;
            }
        } else {
            println!("Preparing catalogue from the local source snapshot…");
            let source = workspace::sources();
            let stamp = fs::read_to_string(source.join("snapshot-date.txt"))?;
            let stamp = stamp.trim();
            crate::validate_snapshot(stamp)?;
            let locales = ["ar", "en", "es", "fr", "he"].map(str::to_owned);
            emit::export(
                Catalog::read(&source, &locales)?,
                &source,
                &staged,
                &locales,
                stamp,
                &tag,
                Some(&census_index::data_file("census-countries.json")),
            )?;
        }
        public_assets(&staged, &tag)?;
        quality::recruitment_with_report(&staged, Some(&run))?;
        let Some((commit, annotation)) = messages else {
            println!("Preview only: dist/, Git and GitHub were not changed.");
            return Ok(false);
        };
        if !terminal::confirm(
            &format!("Publish {tag} (replace dist/, commit, tag and push to origin)?"),
            false,
            true,
        )? {
            cancelled()?;
            return Ok(false);
        }
        install(
            &staged,
            &run,
            &head,
            &branch,
            &tag,
            &tag_ref,
            &commit,
            &annotation,
            remote.as_deref(),
        )?;
        Ok(true)
    })();
    match outcome {
        Ok(published) => {
            if let Err(error) = fs::remove_dir_all(&run) {
                eprintln!("Could not clean {}: {error}", run.display());
            }
            if published {
                println!("[OK] Published {tag}");
            }
            Ok(())
        }
        Err(error) => {
            eprintln!("Stopped. Recovery files: {}", run.display());
            Err(error)
        }
    }
}

/// Stage only verified distribution files, bind the tag to that commit and
/// push the branch and tag atomically. Keep recovery files on any failure.
#[allow(clippy::too_many_arguments)]
fn install(
    staged: &Path,
    run: &Path,
    head: &str,
    branch: &str,
    tag: &str,
    tag_ref: &str,
    commit: &str,
    annotation: &str,
    remote: Option<&str>,
) -> Result<()> {
    if gid(&["rev-parse", "HEAD"])? != head || gid(&["symbolic-ref", "HEAD"])? != branch {
        return Err(err("HEAD changed during preparation; restart release").into());
    }
    clean_status()?;
    let backup = run.join("previous-dist");
    fs::rename("dist", &backup)?;
    if let Err(error) = fs::rename(staged, "dist") {
        fs::rename(&backup, "dist")?;
        return Err(error.into());
    }
    command("git", &["add", "-A", "--", "dist"])?;
    command("git", &["commit", "-m", commit, "--", "dist"])?;
    let files = public_assets(Path::new("dist"), tag)?;
    for file in &files {
        let path = file.to_str().ok_or_else(|| err("Invalid asset path"))?;
        if gid(&["rev-parse", &format!("HEAD:{path}")])?
            != gid(&["hash-object", "--no-filters", path])?
        {
            return Err(err(format!("Committed asset differs: {path}")).into());
        }
    }
    command("git", &["tag", "-a", "-m", annotation, tag])?;
    command(
        "git",
        &[
            "push",
            "--atomic",
            "origin",
            &format!("HEAD:{branch}"),
            tag_ref,
        ],
    )?;
    if let Some(repo) = remote {
        let title = format!("Geo Catalog {tag}");
        if !Command::new("gh")
            .args([
                "release",
                "create",
                tag,
                "--repo",
                repo,
                "--verify-tag",
                "--title",
                &title,
                "--notes",
                annotation,
            ])
            .args(files)
            .status()?
            .success()
        {
            return Err(err(format!("Git tag {tag} was pushed; GitHub asset publication failed. Retry the upload for that tag, not a new bump.")).into());
        }
    }
    Ok(())
}

/// Refuse unexpected attachments even when listed and hashed in a supplied manifest.
fn public_assets(path: &Path, tag: &str) -> Result<Vec<PathBuf>> {
    let files = emit::release_files(path, tag, true)?;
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

fn gid(args: &[&str]) -> io::Result<String> {
    let output = Command::new("git").args(args).output()?;
    if !output.status.success() {
        return Err(err(format!(
            "git {} failed: {}",
            args[0],
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim_end().into())
}
fn command(program: &str, args: &[&str]) -> io::Result<()> {
    if !Command::new(program).args(args).status()?.success() {
        return Err(err(format!(
            "{program} {} failed; later steps were not run",
            args[0]
        )));
    }
    Ok(())
}
fn clean_status() -> io::Result<()> {
    if !gid(&["status", "--porcelain", "--untracked-files=all"])?.is_empty() {
        return Err(err(
            "The checkout has changes. Commit or set them aside before release; only dist/ is staged by release.",
        ));
    }
    Ok(())
}
fn ask(question: &str, default: &str) -> io::Result<Option<String>> {
    print!("  {question} [{default}]: ");
    io::stdout().flush()?;
    let mut answer = String::new();
    if io::stdin().read_line(&mut answer)? == 0 {
        return Ok(None);
    }
    let answer = answer.trim();
    Ok(Some(if answer.is_empty() {
        default.into()
    } else {
        answer.into()
    }))
}
fn cancelled() -> Result<()> {
    println!("Cancelled: no commit, tag or push.");
    Ok(())
}
fn err(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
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
