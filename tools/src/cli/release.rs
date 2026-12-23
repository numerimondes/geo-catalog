//! Validate a complete export before publishing one annotated version.
use super::{
    terminal::{self, Tone, paint},
    workspace,
};
use crate::cli::display::{console_eprintln as eprintln, console_println as println};
use crate::{
    datasets::{
        census::index,
        geography::{Catalog, Result},
    },
    pipeline::{export, freshness, outputs, quality},
};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, BufRead, BufReader, IsTerminal, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const HELP: &str = "Usage: ./platform.sh release [patch|minor|major] [--preview] [--bundle PATH]\n\
Choose a version in a terminal. --preview leaves dist and Git untouched.";

pub fn run(args: impl Iterator<Item = String>) -> Result<()> {
    let mut args = args.peekable();
    let (mut bump, mut input, mut preview) = (None, None, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "--preview" => preview = true,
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
    println!("{}", paint(Tone::Title, "[..] Geo Catalog release"));
    println!();
    println!("  {:<10} {}", "Current", paint(Tone::Accent, old));
    println!("\n  Version options");
    for kind in ["patch", "minor", "major"] {
        println!(
            "    {} {}",
            paint(Tone::Accent, &format!("{kind:<8}")),
            next_version(old, kind)?
        );
    }
    println!();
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
        "\n  Release plan\n    {:<10} {}\n    {:<10} {} -> origin",
        "Version",
        paint(Tone::Accent, &format!("{old} -> {tag}")),
        "Branch",
        branch.trim_start_matches("refs/heads/")
    );
    let changes = reviewed_changes()?;
    if !changes.is_empty() {
        println!("\n  Files included in the release commit");
        for change in &changes {
            println!("    {} {}", change.state, change.path);
        }
    }
    println!();
    if !preview {
        if !gid(&["tag", "--list", &tag])?.is_empty()
            || !progress("Check the Git tag on origin", || {
                Ok(gid(&["ls-remote", "--tags", "origin", &tag_ref])?)
            })?
            .is_empty()
        {
            return Err(err(format!(
                "Tag {tag} already exists; it will not be overwritten"
            ))
            .into());
        }
    }
    let current_sources = workspace::sources();
    let initial_sources = source_state(&current_sources)?;
    let locales = ["ar", "en", "es", "fr", "he"].map(str::to_owned);
    let run = workspace::allocate("release-run")?;
    let fetched = run.join("refreshed-sources");
    let staged = run.join("bundle");
    let outcome = (|| -> Result<bool> {
        println!(
            "\n  {} Check public source files",
            paint(Tone::Accent, "[..]")
        );
        let refreshed = freshness::refresh(&current_sources, &fetched, &locales, &tag)?;
        if refreshed {
            let now = Command::new("date").args(["-u", "+%Y-%m-%d"]).output()?;
            if !now.status.success() {
                return Err(err("Cannot read UTC collection date").into());
            }
            let now = String::from_utf8(now.stdout)?;
            crate::validate_snapshot(now.trim())?;
            fs::write(
                fetched.join("snapshot-date.txt"),
                format!("{}\n", now.trim()),
            )?;
            println!(
                "  {} New source files staged. Rebuild needed.",
                paint(Tone::Success, "[OK]")
            );
        } else {
            println!(
                "  {} Online source files match the local copies.",
                paint(Tone::Success, "[OK]")
            );
        }
        let source = if refreshed {
            &fetched
        } else {
            &current_sources
        };
        let stamp_value = fs::read_to_string(source.join("snapshot-date.txt"))?;
        let stamp = stamp_value.trim();
        crate::validate_snapshot(stamp)?;
        let explicit_bundle = input.is_some() && !refreshed;
        let input = if explicit_bundle {
            input
        } else {
            latest_bundle(&workspace::scratch(), &tag, stamp)?
        };
        println!(
            "\n  {} Prepare and verify the export",
            paint(Tone::Accent, "[..]")
        );
        let mut reused = false;
        if let Some(input) = input {
            println!("    Found a prepared export for {tag} (snapshot {stamp}).");
            let ready = progress(
                "Verify local source fingerprints and prepared files",
                || verify_prepared(&input, &tag, stamp, &source, &locales),
            );
            match ready {
                Ok(files) => {
                    progress("Copy the verified export", || {
                        fs::create_dir(&staged)?;
                        for file in files {
                            fs::copy(
                                &file,
                                staged.join(
                                    file.file_name().ok_or_else(|| err("Invalid asset path"))?,
                                ),
                            )?;
                        }
                        Ok(())
                    })?;
                    reused = true;
                }
                Err(error) if !explicit_bundle => {
                    println!(
                        "  Prepared export cannot be reused ({error}). Rebuilding from current sources."
                    );
                }
                Err(error) => return Err(error),
            }
        }
        if !reused {
            let catalog = progress(
                "Read GeoNames places, language labels and relationships",
                || Catalog::read(&source, &locales),
            )?;
            progress("Write JSON, SQL, licences and manifest", || {
                export::export(
                    catalog,
                    &source,
                    &staged,
                    &locales,
                    stamp,
                    &tag,
                    Some(&index::data_file("census-countries.json")),
                )
            })?;
        }
        progress("Audit the staged export and verify every file", || {
            public_assets(&staged, &tag)?;
            quality::recruitment_with_report(&staged, Some(&run))
        })?;
        progress(
            "Verify JSON and import all SQL exports in isolated databases",
            || outputs::verify(&staged, &run, &tag),
        )?;
        println!("  {} Export verified", paint(Tone::Success, "[OK]"));
        print_verified_export(&staged, &tag, stamp)?;
        println!(
            "    {} Release {tag} is ready: online sources and exported data verified.\n",
            paint(Tone::Success, "[OK]")
        );
        if preview {
            println!(
                "{} Geo Catalog release preview",
                paint(Tone::Success, "[OK]")
            );
            println!("    Preview only. No files or Git refs changed.");
            return Ok(false);
        }
        let default = format!("Release Geo Catalog {tag}");
        let Some(commit) = ask("Commit message", &default)? else {
            cancelled()?;
            return Ok(false);
        };
        let annotation = loop {
            match ask("Use the same message for the tag? (y/n)", "y")?.as_deref() {
                Some("y" | "yes") => break commit.clone(),
                Some("n" | "no") => match ask("Tag message", &default)? {
                    Some(value) => break value,
                    None => {
                        cancelled()?;
                        return Ok(false);
                    }
                },
                None => {
                    cancelled()?;
                    return Ok(false);
                }
                _ => eprintln!("Answer y or n."),
            }
        };

        println!();
        if !ask(&format!("Publish {tag} to origin?"), "y/N")?.is_some_and(|answer| {
            answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes")
        }) {
            cancelled()?;
            return Ok(false);
        }
        if source_state(&current_sources)? != initial_sources {
            return Err(err("Cached sources changed during this release. Start again.").into());
        }
        progress("Recheck the verified inputs and output files", || {
            verify_prepared(&staged, &tag, stamp, &source, &locales).map(|_| ())
        })?;
        if refreshed {
            progress("Install the verified source updates locally", || {
                install_refreshed_sources(&fetched, &current_sources, &run.join("previous-sources"))
            })?;
        }
        println!(
            "\n  {} Publish verified export",
            paint(Tone::Accent, "[..]")
        );
        install(
            &staged,
            &run,
            &head,
            &branch,
            &tag,
            &tag_ref,
            &commit,
            &annotation,
            &changes,
        )?;
        println!("  {} Commit and tag pushed", paint(Tone::Success, "[OK]"));
        Ok(true)
    })();
    match outcome {
        Ok(published) => {
            if let Err(error) = fs::remove_dir_all(&run) {
                eprintln!(
                    "Could not clean {}: {error}",
                    workspace::display_path(&run).display()
                );
            }
            if published {
                println!(
                    "\n{} Geo Catalog release: published {tag}",
                    paint(Tone::Success, "[OK]")
                );
            }
            Ok(())
        }
        Err(error) => {
            eprintln!(
                "Stopped. Recovery files: {}",
                workspace::display_path(&run).display()
            );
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

    changes: &[Change],
) -> Result<()> {
    if gid(&["rev-parse", "HEAD"])? != head || gid(&["symbolic-ref", "HEAD"])? != branch {
        return Err(err("HEAD changed during preparation; restart release").into());
    }
    if reviewed_changes()? != changes {
        return Err(err("Project files changed after review; restart release.").into());
    }
    let backup = run.join("previous-dist");
    fs::rename("dist", &backup)?;
    if let Err(error) = fs::rename(staged, "dist") {
        fs::rename(&backup, "dist")?;
        return Err(error.into());
    }
    let mut paths = vec!["--literal-pathspecs", "add", "-A", "--", "dist"];
    paths.extend(changes.iter().map(|change| change.path.as_str()));
    command("git", &paths)?;
    let index = git_raw(&["diff", "--cached", "--no-renames", "--name-only", "-z"])?;
    for path in index.split('\0').filter(|path| !path.is_empty()) {
        if !path.starts_with("dist/") && !changes.iter().any(|change| change.path == path) {
            return Err(err(format!("Unexpected staged path: {path}")).into());
        }
    }
    progress("Commit the verified files", || {
        Ok(command("git", &["commit", "-m", commit])?)
    })?;
    let files = public_assets(Path::new("dist"), tag)?;
    let (manifest, version) = terminal::committed_bundle("HEAD", tag)?
        .ok_or_else(|| err("The release commit has no catalogue manifest"))?;
    if manifest != fs::read("dist/manifest.json")?
        || version.as_deref() != Some(fs::read("dist/VERSION")?.as_slice())
    {
        return Err(
            err("The committed manifest or VERSION differs from the validated bundle").into(),
        );
    }
    for file in &files {
        let path = file.to_str().ok_or_else(|| err("Invalid asset path"))?;
        if gid(&["rev-parse", &format!("HEAD:{path}")])?
            != gid(&["hash-object", "--no-filters", path])?
        {
            return Err(err(format!("Committed asset differs: {path}")).into());
        }
    }
    progress("Create the annotated tag", || {
        Ok(command("git", &["tag", "-a", "-m", annotation, tag])?)
    })?;
    progress("Push the commit and tag together", || {
        Ok(command(
            "git",
            &[
                "push",
                "--atomic",
                "--progress",
                "origin",
                &format!("HEAD:{branch}"),
                tag_ref,
            ],
        )?)
    })?;
    Ok(())
}

/// Refuse unexpected attachments even when listed and hashed in a supplied manifest.
fn public_assets(path: &Path, tag: &str) -> Result<Vec<PathBuf>> {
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

/// Reject concurrent cache changes rather than overwriting a detached refresh.
fn source_state(
    source: &Path,
) -> io::Result<::std::collections::BTreeMap<String, (u64, ::std::time::SystemTime)>> {
    let mut state = ::std::collections::BTreeMap::new();
    let entries = match fs::read_dir(source) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(state),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = entry?;
        let meta = fs::symlink_metadata(entry.path())?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| err("Invalid source cache filename"))?;
        state.insert(name, (meta.len(), meta.modified()?));
    }
    Ok(state)
}

/// Promote reviewed files one at a time, keeping existing unrelated material.
/// Old copies remain available for rollback if a filesystem operation fails.
fn install_refreshed_sources(staged: &Path, active: &Path, backup: &Path) -> Result<()> {
    fs::create_dir_all(active)?;
    fs::create_dir(backup)?;
    let mut replacements = Vec::new();
    for file in fs::read_dir(staged)? {
        let file = file?;
        let name = file.file_name();
        if !file.file_type()?.is_file() {
            return Err(err("A refreshed source is not a regular file").into());
        }
        let dest = active.join(&name);
        let saved = backup.join(&name);
        let had_old = match fs::symlink_metadata(&dest) {
            Ok(meta) if meta.is_file() => {
                fs::hard_link(&dest, &saved).or_else(|_| fs::copy(&dest, &saved).map(|_| ()))?;
                true
            }
            Ok(_) => return Err(err("A source cache destination is not a regular file").into()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => false,
            Err(error) => return Err(error.into()),
        };
        replacements.push((file.path(), dest, saved, had_old));
    }
    for (index, (download, dest, _, _)) in replacements.iter().enumerate() {
        if let Err(error) = fs::rename(download, dest) {
            for (_, replaced, saved, had_old) in replacements[..index].iter().rev() {
                if *had_old {
                    fs::rename(saved, replaced)?;
                } else {
                    fs::remove_file(replaced)?;
                }
            }
            return Err(error.into());
        }
    }
    Ok(())
}

/// Explain exactly what has passed before asking for a commit or tag message.
fn print_verified_export(path: &Path, tag: &str, stamp: &str) -> Result<()> {
    let bytes = fs::read(path.join("manifest.json"))?;
    let manifest: serde_json::Value = serde_json::from_slice(&bytes)?;
    println!("\n  Verified export: {}", paint(Tone::Success, tag));
    println!("    Local source snapshot: {stamp}");
    println!("    Manifest SHA-256: {:x}", Sha256::digest(&bytes));
    if let Some(sources) = manifest["sources"].as_array() {
        println!("    Local inputs matched to the manifest:");
        for source in sources {
            let file = &source["file"];
            let name = file["path"].as_str().unwrap_or("unknown");
            let hash = file["sha256"].as_str().unwrap_or_default();
            println!(
                "      {} {name:<33} SHA-256 {}",
                paint(Tone::Success, "[OK]"),
                hash.get(..12).unwrap_or(hash)
            );
        }
    }
    println!("    Verified rows:");
    if let Some(datasets) = manifest["datasets"].as_array() {
        let keys = [
            "countries",
            "regions",
            "cities",
            "currencies",
            "territory_currencies",
            "territory_languages",
            "domain_extensions",
            "domain_registrars",
            "domain_provider_directories",
        ];
        for key in keys {
            if let Some(entry) = datasets.iter().find(|entry| entry["key"] == key) {
                println!("    {:<28} {}", key.replace('_', " "), entry["rows"]);
            }
        }
    }
    println!("    No changes have been made to dist/ or Git.\n");
    Ok(())
}

/// Find completed, matching bundles only. Partial export directories and old
/// versions are never candidates; file content is checked in a separate step.
fn latest_bundle(scratch: &Path, tag: &str, stamp: &str) -> Result<Option<PathBuf>> {
    let mut newest = None;
    let expected = format!("{tag}\n");
    for entry in fs::read_dir(scratch)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        for path in [
            entry.path(),
            entry.path().join("bundle"),
            entry.path().join("dist"),
        ] {
            if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) {
                continue;
            }
            if fs::read_to_string(path.join("VERSION")).as_deref().ok() != Some(expected.as_str()) {
                continue;
            }
            let manifest_path = path.join("manifest.json");
            let Ok(meta) = fs::symlink_metadata(&manifest_path) else {
                continue;
            };
            if !meta.is_file() || meta.len() > 1_048_576 {
                continue;
            }
            let Ok(manifest) = fs::read(&manifest_path).and_then(|bytes| {
                serde_json::from_slice::<serde_json::Value>(&bytes).map_err(io::Error::other)
            }) else {
                continue;
            };
            if manifest["tag"] != tag || manifest["snapshot"] != stamp {
                continue;
            }
            let modified = meta.modified()?;
            if newest.as_ref().is_none_or(|(time, _)| modified > *time) {
                newest = Some((modified, path));
            }
        }
    }
    Ok(newest.map(|(_, path)| path))
}

fn verify_prepared(
    path: &Path,
    tag: &str,
    stamp: &str,
    source: &Path,
    locales: &[String],
) -> Result<Vec<PathBuf>> {
    let manifest: serde_json::Value =
        serde_json::from_reader(fs::File::open(path.join("manifest.json"))?)?;
    if manifest["snapshot"] != stamp
        || manifest["locales"] != serde_json::json!(locales)
        || manifest["sources"] != serde_json::json!(export::source_manifest(source, locales, tag)?)
    {
        return Err(err("the version's source snapshot or input files changed").into());
    }
    let mut current: serde_json::Value =
        serde_json::from_reader(fs::File::open(index::data_file("census-countries.json"))?)?;
    current["countries"]
        .as_array_mut()
        .ok_or_else(|| err("Invalid census reference"))?
        .retain(|row| row["country_code"] != crate::datasets::geography::GROUPED_SOURCE);
    let exported: serde_json::Value =
        serde_json::from_reader(fs::File::open(path.join("census-countries.json"))?)?;
    if current != exported {
        return Err(err("the census reference changed").into());
    }
    if path.join("LICENSE-UNICODE.txt").exists()
        && fs::read(path.join("LICENSE-UNICODE.txt"))?
            != include_bytes!("../../../data/licenses/Unicode-3.0.txt")
    {
        return Err(err("the Unicode notice changed").into());
    }
    public_assets(path, tag)
}

/// Report the active operation even while its libraries are doing blocking work.
fn progress<T>(label: &str, work: impl FnOnce() -> Result<T>) -> Result<T> {
    let started = Instant::now();
    println!("    {} {label}", paint(Tone::Accent, "[..]"));
    let result = thread::scope(|scope| {
        let (finished, tick) = mpsc::channel::<()>();
        scope.spawn(move || {
            while matches!(
                tick.recv_timeout(Duration::from_secs(3)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                println!("         {label}: {}s elapsed", started.elapsed().as_secs());
            }
        });
        let result = work();
        drop(finished);
        result
    });
    if result.is_ok() {
        println!(
            "    {} {label} ({:.1}s)",
            paint(Tone::Success, "[OK]"),
            started.elapsed().as_secs_f64()
        );
    }
    result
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
fn relay(stream: impl Read, error_stream: bool) -> io::Result<()> {
    let mut lines = BufReader::new(stream);
    let mut bytes = Vec::new();
    while lines.read_until(b'\n', &mut bytes)? != 0 {
        let text = String::from_utf8_lossy(&bytes);
        let final_status = text
            .trim_end_matches(['\r', '\n'])
            .rsplit('\r')
            .next()
            .unwrap_or_default();
        if !final_status.is_empty() {
            let line = format!("      {final_status}");
            if error_stream {
                super::display::error(&line);
            } else {
                super::display::line(&line);
            }
        }
        bytes.clear();
    }
    Ok(())
}

fn command(program: &str, args: &[&str]) -> io::Result<()> {
    let mut child = Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| err("Missing command output"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| err("Missing command diagnostics"))?;
    let status = thread::scope(|scope| -> io::Result<_> {
        let out = scope.spawn(move || relay(stdout, false));
        let errors = scope.spawn(move || relay(stderr, true));
        let status = child.wait()?;
        out.join().map_err(|_| err("Output relay stopped"))??;
        errors
            .join()
            .map_err(|_| err("Diagnostics relay stopped"))??;
        Ok(status)
    })?;
    if !status.success() {
        return Err(err(format!(
            "{program} {} failed; later steps were not run",
            args[0]
        )));
    }
    Ok(())
}
#[derive(Debug, PartialEq, Eq)]
struct Change {
    state: String,
    path: String,
    blob: Option<String>,
}

/// Review only recognised repo files. Unknown paths are never staged, and
/// existing changes to dist/ cannot be overwritten by a prepared export.
fn reviewed_changes() -> Result<Vec<Change>> {
    let status = git_raw(&[
        "status",
        "--porcelain=v1",
        "-z",
        "--no-renames",
        "--untracked-files=all",
    ])?;
    let mut changes = Vec::new();
    for item in status.split('\0').filter(|item| !item.is_empty()) {
        let state = item.get(..2).ok_or_else(|| err("Invalid Git status"))?;
        let path = item.get(3..).ok_or_else(|| err("Invalid Git path"))?;
        if state.contains('U') || matches!(state, "AA" | "DD") || path.chars().any(char::is_control)
        {
            return Err(err("Resolve the Git conflicts or invalid paths before releasing").into());
        }
        if !publishable_project_path(path) {
            return Err(err(format!("Not part of this release: {path}. Keep private files ignored or outside the checkout; release will not stage this path.")).into());
        }
        let blob = match fs::symlink_metadata(path) {
            Ok(meta) if meta.is_file() && path.ends_with("/.gitkeep") && meta.len() != 0 => {
                return Err(err(format!("A directory marker must be empty: {path}")).into());
            }
            Ok(meta) if meta.is_file() => Some(gid(&["hash-object", "--no-filters", "--", path])?),
            Ok(_) => {
                return Err(err(format!(
                    "Release will not stage a link or special file: {path}"
                ))
                .into());
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        changes.push(Change {
            state: state.to_owned(),
            path: path.to_owned(),
            blob,
        });
    }
    changes.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(changes)
}
fn publishable_project_path(path: &str) -> bool {
    let ordinary = path
        .split('/')
        .all(|part| !part.is_empty() && !part.starts_with('.'));
    matches!(
        path,
        ".gitignore"
            | "platform.sh"
            | "README.md"
            | "LICENSE"
            | "tools/Cargo.toml"
            | "tools/Cargo.lock"
            | "data/census-countries.json"
            | "data/census-country-aliases.json"
            | "data/census-sources.json"
            | "data/domain-provider-directories.json"
            | "data/domains/domain-provider-directories.json"
            | "data/census/census-countries.json"
            | "data/census/census-country-aliases.json"
            | "data/census/census-sources.json"
            | "data/upstream-sources.json"
            | "data/telephony/.gitkeep"
            | "tmp/.gitkeep"
    ) || ordinary
        && ((path.starts_with("docs/") && path.ends_with(".en.md"))
            || ((path.starts_with("tools/src/") || path.starts_with("tools/tests/"))
                && path.ends_with(".rs"))
            || (path.starts_with("data/licenses/") && path.ends_with(".txt"))
            || (path.starts_with("data/telephony/libphonenumber-")
                && (path.ends_with("/LICENSE") || path.ends_with("/PhoneNumberMetadata.xml"))))
}
fn git_raw(args: &[&str]) -> io::Result<String> {
    let result = Command::new("git").args(args).output()?;
    if !result.status.success() {
        return Err(err(format!("git {} failed", args[0])));
    }
    String::from_utf8(result.stdout).map_err(io::Error::other)
}
fn ask(question: &str, default: &str) -> io::Result<Option<String>> {
    super::display::prompt(&format!("  {} [{default}]:", paint(Tone::Accent, question)));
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
    println!("[CANCELLED] Geo Catalog release");
    println!("    No commit, tag or push.");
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
