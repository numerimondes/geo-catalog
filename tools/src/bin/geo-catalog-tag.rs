//! Git-only tag management. Export and GitHub release upload are separate commands.
#[path = "../cli/terminal.rs"]
mod terminal;

use std::{
    env,
    io::{self, IsTerminal, Write},
    process::{Command, ExitCode, Output},
};

const HELP: &str = "Usage: ./platform.sh tag [VERSION] [-i | --preview | --create | --push]
  tag                     Suggest a committed export and guide you in a terminal
  tag v0.1.0              Use this version directly
  --preview               Show the plan without prompts or changes
  --create / --push       Perform only this operation after confirmation
  -i / --interactive      Require a terminal for prompts
  --yes                   Confirm an explicit --create or --push in automation
  --tag VERSION           Also accepted instead of positional VERSION";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Action {
    #[default]
    Auto,
    Preview,
    Create,
    Push,
}

#[derive(Debug, Default)]
struct Options {
    tag: Option<String>,
    action: Action,
    yes: bool,
    interactive: bool,
    help: bool,
}

fn main() -> ExitCode {
    match Options::parse(env::args().skip(1)).and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Geo Catalog tag: {error}");
            ExitCode::FAILURE
        }
    }
}

impl Options {
    fn parse(args: impl IntoIterator<Item = String>) -> io::Result<Self> {
        let mut args = args.into_iter();
        let mut options = Self::default();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-h" | "--help" => options.help = true,
                "--preview" if options.action == Action::Auto => options.action = Action::Preview,
                "--create" if options.action == Action::Auto => options.action = Action::Create,
                "--push" if options.action == Action::Auto => options.action = Action::Push,
                "--yes" if !options.yes => options.yes = true,
                "-i" | "--interactive" if !options.interactive => options.interactive = true,
                "--tag" if options.tag.is_none() => {
                    let tag = args
                        .next()
                        .ok_or_else(|| io::Error::other("--tag needs a version"))?;
                    terminal::validate_tag(&tag)?;
                    options.tag = Some(tag);
                }
                tag if !tag.starts_with('-') && options.tag.is_none() => {
                    terminal::validate_tag(tag)?;
                    options.tag = Some(arg);
                }
                _ => {
                    return Err(io::Error::other(format!(
                        "Unexpected or conflicting argument: {arg}. See tag --help."
                    )));
                }
            }
        }
        if options.yes
            && (!matches!(options.action, Action::Create | Action::Push)
                || options.interactive
                || options.tag.is_none())
        {
            return Err(io::Error::other(
                "--yes needs a version and exactly one of --create or --push, without -i",
            ));
        }
        Ok(options)
    }
}

/// Only propose exports committed at HEAD, never directories left by a local
/// recipe. Sort numeric components so v0.10.0 correctly follows v0.9.0.
fn committed_versions() -> io::Result<Vec<String>> {
    let flat = Command::new("git")
        .args(["show", "HEAD:dist/VERSION"])
        .output()?;
    if flat.status.success() {
        let tag = String::from_utf8_lossy(&flat.stdout).trim().to_owned();
        terminal::validate_tag(&tag)?;
        terminal::committed_bundle("HEAD", &tag)?;
        return Ok(vec![tag]);
    }
    let files = git(&["ls-tree", "-r", "--name-only", "HEAD", "--", "dist"])?;
    let mut versions = Vec::new();
    for path in String::from_utf8_lossy(&files.stdout).lines() {
        let Some(tag) = path
            .strip_prefix("dist/")
            .and_then(|p| p.strip_suffix("/manifest.json"))
        else {
            continue;
        };
        if terminal::validate_tag(tag).is_ok() {
            let parts: Vec<_> = tag[1..]
                .split('.')
                .map(|p| (p.len(), p.to_owned()))
                .collect();
            versions.push((parts, tag.to_owned()));
        }
    }
    versions.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    Ok(versions.into_iter().map(|(_, tag)| tag).collect())
}

fn choose_version(versions: &[String]) -> io::Result<Option<String>> {
    let default = versions.first().ok_or_else(|| {
        io::Error::other("No committed export. Export a version and commit dist/ first.")
    })?;
    print!("  Version [{default}] (q to cancel): ");
    io::stdout().flush()?;
    let mut answer = String::new();
    if io::stdin().read_line(&mut answer)? == 0 || matches!(answer.trim(), "q" | "quit") {
        return Ok(None);
    }
    let input = answer.trim();
    let tag = if input.is_empty() {
        default.clone()
    } else if input.starts_with('v') {
        input.to_owned()
    } else {
        format!("v{input}")
    };
    terminal::validate_tag(&tag)?;
    Ok(Some(tag))
}

/// Preview, create and push target explicit refs. Push never retags a version
/// and the guided path never touches a branch or creates a GitHub release.
fn run(options: Options) -> io::Result<()> {
    if options.help {
        println!("{HELP}");
        return Ok(());
    }
    let tty = io::stdin().is_terminal() && io::stdout().is_terminal();
    if options.interactive && !tty {
        return Err(io::Error::other("Interactive mode requires a terminal"));
    }
    let guided = options.action == Action::Auto && tty;
    if options.tag.is_none() && !guided {
        if options.action == Action::Auto {
            println!("{HELP}");
            return Ok(());
        }
        return Err(io::Error::other("Specify a version, for example v0.1.0"));
    }
    terminal::heading("GEO CATALOG - GIT TAG");
    let tag = match options.tag {
        Some(tag) => tag,
        None => match choose_version(&committed_versions()?)? {
            Some(tag) => tag,
            None => {
                println!("Cancelled: no Git changes.");
                return Ok(());
            }
        },
    };
    let reference = format!("refs/tags/{tag}");
    let exists = Command::new("git")
        .args(["show-ref", "--verify", "--quiet", &reference])
        .status()?
        .success();
    let target = if options.action == Action::Push || (options.action != Action::Create && exists) {
        reference.as_str()
    } else {
        "HEAD"
    };
    let commit = git(&["rev-parse", "--verify", &format!("{target}^{{commit}}")])?;
    let commit = String::from_utf8_lossy(&commit.stdout);
    let commit = commit.trim();
    let short = git(&["rev-parse", "--short", commit])?;
    println!(
        "  Version   {tag}\n  Commit    {}\n  Local tag {}",
        String::from_utf8_lossy(&short.stdout).trim(),
        if exists {
            "already exists"
        } else {
            "not yet created"
        }
    );
    let exported = terminal::committed_bundle(commit, &tag)?.is_some();
    let preview = options.action == Action::Preview || (options.action == Action::Auto && !guided);
    if !exported {
        let message = format!(
            "Export {tag} and commit dist/ with its VERSION and manifest before tagging it."
        );
        if !preview {
            return Err(io::Error::other(message));
        }
        println!(
            "  {}      {message}",
            terminal::paint(terminal::Tone::Accent, "Next")
        );
    }
    if preview {
        println!("Preview only: no Git changes.");
        return Ok(());
    }
    if options.action == Action::Create && exists {
        return Err(io::Error::other(format!(
            "{tag} already exists locally; use --push to send it to origin"
        )));
    }
    if guided && !exists || options.action == Action::Create {
        if !terminal::confirm(
            &format!("Create annotated tag {tag} locally?"),
            options.yes,
            tty,
        )? {
            println!("Cancelled: no Git changes.");
            return Ok(());
        }
        git(&[
            "tag",
            "-a",
            &tag,
            "-m",
            &format!("Geo Catalog {tag}"),
            commit,
        ])?;
        println!(
            "{}  Created local tag {tag}",
            terminal::paint(terminal::Tone::Success, "[OK]")
        );
    }
    if guided || options.action == Action::Push {
        if terminal::confirm(&format!("Push {tag} to origin?"), options.yes, tty)? {
            git(&["push", "origin", &reference])?;
            println!(
                "{}  Pushed {tag} to origin",
                terminal::paint(terminal::Tone::Success, "[OK]")
            );
        } else {
            println!("Nothing pushed. {tag} remains local.");
        }
    }
    Ok(())
}

fn git(args: &[&str]) -> io::Result<Output> {
    let output = Command::new("git").args(args).output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> io::Result<Options> {
        Options::parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn positional_and_named_versions_work_in_either_order() {
        for args in [vec!["v0.1.0", "-i"], vec!["-i", "--tag", "v0.1.0"]] {
            let options = parse(&args).unwrap();
            assert!(options.interactive);
            assert_eq!(options.tag.as_deref(), Some("v0.1.0"));
            assert_eq!(options.action, Action::Auto);
        }
    }

    #[test]
    fn automation_confirms_only_one_explicit_operation() {
        for args in [
            vec!["v0.1.0", "--yes"],
            vec!["--push", "--yes"],
            vec!["v0.1.0", "--create", "--push"],
        ] {
            assert!(parse(&args).is_err());
        }
        assert_eq!(
            parse(&["v0.1.0", "--push", "--yes"]).unwrap().action,
            Action::Push
        );
    }
}
