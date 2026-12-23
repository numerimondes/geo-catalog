//! Local version/tag orchestration. GitHub Actions now owns generation and publication.
use super::{
    terminal::{self, paint, Tone},
    workspace,
};
use crate::datasets::geography::Result;
use std::{
    collections::BTreeMap,
    fs,
    io::{self, IsTerminal, Write},
    path::PathBuf,
    process::Command,
};

pub fn run(args: impl Iterator<Item = String>) -> Result<()> {
    let mut bump = None;
    let mut preview = false;
    let mut args = args;
    let mut requested_bundle = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "patch" | "minor" | "major" if bump.is_none() => bump = Some(arg),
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
    println!();
    terminal::heading("+-- Geo Catalog release --+");
    println!();
    // The remote is authoritative. A locally created tag is an explicit
    // pending operation, not a version upgrade until it has reached origin.
    let state = read_tags()?;
    let old = state.remote_version()?;
    if let Some(pending) = state.pending()? {
        if preview {
            return Err(err(format!(
                "Unpublished local tag {pending}; resolve it before previewing"
            ))
            .into());
        }
        return resolve_pending(&state, &pending);
    }
    println!("  Current version: {}", paint(Tone::Accent, &old));
    println!();
    let bump = match bump {
        Some(bump) => bump,
        None => match choose_bump()? {
            Some(bump) => bump,
            None => {
                println!("  {} Cancelled.", paint(Tone::Warning, "[--]"));
                return Ok(());
            }
        },
    };
    let tag = next_version(&old, &bump)?;
    println!(
        "  {} -> {}",
        paint(Tone::Accent, &old),
        paint(Tone::Success, &tag)
    );
    // Preview is deliberately read-only with respect to Git. It may generate
    // an export locally, but never creates, deletes or publishes any tag.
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
    // Only reviewed and already pushed source may get a new release tag.
    println!("  {} Checking working tree", paint(Tone::Accent, "[..]"));
    if !git(&["status", "--porcelain"])?.trim().is_empty() {
        return Err(io::Error::other(
            "Commit current source changes before creating the release tag",
        )
        .into());
    }
    println!("      {} Working tree clean", paint(Tone::Success, "[OK]"));
    let branch = git(&["symbolic-ref", "--short", "HEAD"])?;
    let head = git(&["rev-parse", "HEAD"])?;
    let remote_branch = format!("refs/heads/{}", branch.trim());
    println!(
        "  {} Checking branch synchronization with origin",
        paint(Tone::Accent, "[..]")
    );
    let remote = git(&["ls-remote", "origin", &remote_branch])?;
    if remote.split_whitespace().next() != Some(head.trim()) {
        return Err(
            io::Error::other("Push the reviewed source commit before creating the tag").into(),
        );
    }
    println!(
        "      {} Branch matches origin",
        paint(Tone::Success, "[OK]")
    );
    let tag_ref = format!("refs/tags/{tag}");
    println!(
        "  {} Checking availability of {tag}",
        paint(Tone::Accent, "[..]")
    );
    if !git(&["ls-remote", "origin", &tag_ref])?.trim().is_empty() {
        return Err(
            io::Error::other("Release tag already exists; it will not be overwritten").into(),
        );
    }
    println!("      {} Tag is available", paint(Tone::Success, "[OK]"));
    println!();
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
    // Recheck after the human confirmation. Another maintainer may have released
    // a higher version while the prompt was open.
    let state = read_tags()?;
    if state.pending()?.is_some() {
        return Err(err("A new unpublished local tag appeared; restart release").into());
    }
    let highest = state.remote_version()?;
    if version_parts(&tag)? <= version_parts(&highest)? {
        return Err(err(format!(
            "Version {tag} is no longer above {highest}; restart release"
        ))
        .into());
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

// Compare numeric SemVer triples, not dates or lexicographic strings.
fn version_parts(tag: &str) -> io::Result<[u64; 3]> {
    terminal::validate_tag(tag)?;
    let parts = tag[1..]
        .split('.')
        .map(str::parse::<u64>)
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|_| err("Version outside supported range"))?;
    parts
        .try_into()
        .map_err(|_| err("Expected three version parts"))
}

fn highest_version<'a>(tags: impl Iterator<Item = &'a str>) -> io::Result<String> {
    let mut highest = [0, 0, 0];
    for tag in tags.filter(|tag| terminal::validate_tag(tag).is_ok()) {
        highest = highest.max(version_parts(tag)?);
    }
    Ok(format!("v{}.{}.{}", highest[0], highest[1], highest[2]))
}

type Tags = BTreeMap<String, String>;

/// Raw ref identities distinguish an unpublished tag from a same-name conflict.
/// A same-name conflict must never be repaired by overwriting either ref.
struct TagState {
    local: Tags,
    remote: Tags,
}

impl TagState {
    fn remote_version(&self) -> io::Result<String> {
        highest_version(self.remote.keys().map(String::as_str))
    }

    fn pending(&self) -> io::Result<Option<String>> {
        let mut pending = Vec::new();
        for (tag, sha) in &self.local {
            match self.remote.get(tag) {
                Some(remote) if remote != sha => {
                    return Err(err(format!(
                        "Tag {tag} differs locally and on origin; resolve the conflict manually"
                    )));
                }
                None => pending.push((version_parts(tag)?, tag)),
                _ => {}
            }
        }
        pending.sort_by_key(|(version, _)| *version);
        if !pending.is_empty() {
            println!("  {} Unpublished local tags:", paint(Tone::Warning, "[!!]"));
            for (_, tag) in &pending {
                println!("      {tag}");
            }
        }
        Ok(pending.first().map(|(_, tag)| (*tag).clone()))
    }
}

fn parse_tags(text: &str) -> io::Result<Tags> {
    let mut tags = Tags::new();
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let Some(sha) = fields.next() else { continue };
        let Some(tag) = fields.next().and_then(|r| r.strip_prefix("refs/tags/")) else {
            continue;
        };
        if terminal::validate_tag(tag).is_ok() {
            version_parts(tag)?;
            tags.insert(tag.to_owned(), sha.to_owned());
        }
    }
    Ok(tags)
}

fn read_tags() -> io::Result<TagState> {
    println!("  {} Checking local Git tags", paint(Tone::Accent, "[..]"));
    let local = parse_tags(&git(&[
        "for-each-ref",
        "--format=%(objectname) %(refname)",
        "refs/tags",
    ])?)?;
    let local_max = highest_version(local.keys().map(String::as_str))?;
    println!(
        "      {} Latest local tag: {local_max}",
        paint(Tone::Success, "[OK]")
    );
    println!(
        "  {} Checking remote Git tags (origin)",
        paint(Tone::Accent, "[..]")
    );
    let remote = parse_tags(&git(&["ls-remote", "--tags", "--refs", "origin"])?)?;
    let state = TagState { local, remote };
    println!(
        "      {} Latest remote tag: {}",
        paint(Tone::Success, "[OK]"),
        state.remote_version()?
    );
    Ok(state)
}

fn ask(question: &str) -> io::Result<String> {
    super::display::prompt(&paint(Tone::Warning, question));
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(answer.trim().to_ascii_lowercase())
}

fn confirmed(question: &str) -> io::Result<bool> {
    Ok(matches!(ask(question)?.as_str(), "y" | "yes"))
}

/// Resolve precisely one pending tag per invocation. Publishing or deleting is
/// a deliberate user action with a second confirmation; cancel is the default.
/// A stale tag can still be published if it points to already-reviewed remote
/// history and is newer than every remote release tag.
fn resolve_pending(state: &TagState, tag: &str) -> Result<()> {
    if !io::stdin().is_terminal() {
        return Err(err("An unpublished local tag requires a terminal choice").into());
    }
    let tag_ref = format!("refs/tags/{tag}");
    let commit = git(&["rev-parse", &format!("{tag_ref}^{{commit}}")])?;
    let head = git(&["rev-parse", "HEAD"])?;
    println!(
        "  {} Inspecting local tag {tag}",
        paint(Tone::Accent, "[..]")
    );
    println!("      Tagged commit: {}", commit.trim());
    println!("      Current HEAD:  {}", head.trim());
    let dirty = !git(&["status", "--porcelain"])?.trim().is_empty();
    let stale = commit.trim() != head.trim() || dirty;
    if stale {
        println!(
            "  {} This tag does not contain your latest modifications.",
            paint(Tone::Warning, "[!!]")
        );
        println!("      Consider deleting it and creating a new tag instead.");
    }
    let remote_version = state.remote_version()?;
    let can_publish = version_parts(tag)? > version_parts(&remote_version)?;
    if !can_publish {
        println!(
            "  {} {tag} is not newer than {remote_version}; publication is blocked.",
            paint(Tone::Warning, "[!!]")
        );
    }
    let original = state
        .local
        .get(tag)
        .ok_or_else(|| err("Local tag disappeared"))?;
    loop {
        let prompt = if can_publish {
            "  Unpublished tag: [publish/delete/cancel]:"
        } else {
            "  Unpublished tag: [delete/cancel]:"
        };
        match ask(prompt)?.as_str() {
            "publish" if can_publish => {
                // Do not push a tag that would transmit an unreviewed commit to origin.
                let branch = git(&["symbolic-ref", "--short", "HEAD"])?;
                let branch_ref = format!("refs/heads/{}", branch.trim());
                println!(
                    "  {} Checking that tagged commit is already on origin",
                    paint(Tone::Accent, "[..]")
                );
                let published = git(&["ls-remote", "origin", &branch_ref])?;
                let published = published
                    .split_whitespace()
                    .next()
                    .ok_or_else(|| err("Current branch has not been pushed"))?;
                let ancestor = Command::new("git")
                    .args(["merge-base", "--is-ancestor", commit.trim(), published])
                    .status()?;
                if !ancestor.success() {
                    return Err(err("Tagged commit is not verified on the remote branch; push reviewed source first").into());
                }
                println!(
                    "      {} Tagged commit is on origin",
                    paint(Tone::Success, "[OK]")
                );
                let question = if stale {
                    format!("  Publish older tag {tag} anyway? [y/N]")
                } else {
                    format!("  Publish existing tag {tag}? [y/N]")
                };
                if !confirmed(&question)? {
                    break;
                }
                let current = read_tags()?;
                if current.local.get(tag) != Some(original)
                    || current.remote.contains_key(tag)
                    || version_parts(tag)? <= version_parts(&current.remote_version()?)?
                {
                    return Err(err("Tag state changed; restart release").into());
                }
                git(&["push", "origin", &tag_ref])?;
                println!(
                    "  {} Tag {tag} pushed. GitHub Actions will publish the release.",
                    paint(Tone::Success, "[OK]")
                );
                return Ok(());
            }
            "delete" => {
                if !confirmed(&format!("  Delete local tag {tag} only? [y/N]"))? {
                    break;
                }
                let current = read_tags()?;
                if current.local.get(tag) != Some(original) || current.remote.contains_key(tag) {
                    return Err(err("Tag state changed; restart release").into());
                }
                // Compare-and-delete; never delete remote refs or a changed local ref.
                git(&["update-ref", "-d", &tag_ref, original])?;
                println!(
                    "  {} Deleted local tag {tag}. Run release again.",
                    paint(Tone::Success, "[OK]")
                );
                return Ok(());
            }
            "" | "cancel" => break,
            _ => println!(
                "  {} Enter an available action.",
                paint(Tone::Warning, "[!!]")
            ),
        }
    }
    println!("  {} Cancelled.", paint(Tone::Warning, "[--]"));
    Ok(())
}

fn choose_bump() -> io::Result<Option<String>> {
    if !io::stdin().is_terminal() {
        return Err(err(
            "Select patch, minor or major explicitly in noninteractive mode",
        ));
    }
    loop {
        super::display::prompt(&paint(Tone::Warning, "  Release type [patch/minor/major]:"));
        io::stdout().flush()?;
        let mut answer = String::new();
        if io::stdin().read_line(&mut answer)? == 0 {
            return Ok(None);
        }
        match answer.trim().to_ascii_lowercase().as_str() {
            "patch" => return Ok(Some("patch".to_owned())),
            "minor" => return Ok(Some("minor".to_owned())),
            "major" => return Ok(Some("major".to_owned())),
            "" | "cancel" => return Ok(None),
            _ => println!(
                "  {} Enter patch, minor or major.",
                paint(Tone::Warning, "[!!]")
            ),
        }
    }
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

fn next_version(current: &str, bump: &str) -> io::Result<String> {
    let mut parts = version_parts(current)?;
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
    use super::{highest_version, next_version, parse_tags, TagState};
    #[test]
    fn unpublished_and_divergent_tags_are_detected() {
        let remote = parse_tags("aaa refs/tags/v500.1.1\n").unwrap();
        let local =
            parse_tags("aaa refs/tags/v500.1.1\nbbb refs/tags/v500.1.2\nccc refs/tags/v501.0.0\n")
                .unwrap();
        let state = TagState { local, remote };
        assert_eq!(state.remote_version().unwrap(), "v500.1.1");
        assert_eq!(state.pending().unwrap().as_deref(), Some("v500.1.2"));
        let state = TagState {
            local: parse_tags("xyz refs/tags/v500.1.1\n").unwrap(),
            remote: state.remote,
        };
        assert!(state.pending().is_err());
    }
    #[test]
    fn highest_tag_is_numeric_and_never_rolls_back() {
        assert_eq!(
            highest_version(
                [
                    "v0.2.1",
                    "v3.0.0",
                    "v500.1.1",
                    "v9.99.99",
                    "v500.2.0",
                    "unrelated",
                    "v501.0.0-rc.1"
                ]
                .into_iter()
            )
            .unwrap(),
            "v500.2.0"
        );
        assert_eq!(next_version("v500.1.1", "major").unwrap(), "v501.0.0");
        assert!(highest_version(["v18446744073709551616.0.0"].into_iter()).is_err());
    }
    #[test]
    fn version_increments_and_resets_lower_parts() {
        assert_eq!(next_version("v3.17.21", "patch").unwrap(), "v3.17.22");
        assert_eq!(next_version("v3.17.21", "minor").unwrap(), "v3.18.0");
        assert_eq!(next_version("v3.17.21", "major").unwrap(), "v4.0.0");
        assert!(next_version("v3.17.21", "v9.0.0").is_err());
    }
}
