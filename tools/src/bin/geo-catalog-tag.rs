//! Git-only tag management. Export and GitHub release upload are separate commands.
#[path = "../terminal.rs"]
mod terminal;

use std::{
    env, io,
    process::{Command, ExitCode, Output},
};

const HELP: &str = "Usage: ./platform.sh tag --tag v0.1.0 [--create | --push]\n\
Without a flag: show the plan. --create: tag HEAD locally.\n\
--push: push an existing tag to origin. Pass -i for confirmation prompts.\n\
In automation, pass --yes to explicitly confirm without a prompt.";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Geo Catalog tag: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Never tag a work-in-progress snapshot: the export manifest must already be
/// committed. Each invocation previews or applies exactly one Git operation.
fn run() -> io::Result<()> {
    let mut args = env::args().skip(1);
    let Some(flag) = args.next() else {
        println!("{HELP}");
        return Ok(());
    };
    if matches!(flag.as_str(), "-h" | "--help") {
        println!("{HELP}");
        return Ok(());
    }
    if flag != "--tag" {
        return Err(io::Error::other(HELP));
    }
    let tag = args.next().ok_or_else(|| io::Error::other(HELP))?;
    terminal::validate_tag(&tag)?;
    let (mut action, mut yes, mut interactive) = ("preview", false, false);
    for arg in args {
        match arg.as_str() {
            "--create" | "--push" if action == "preview" => {
                action = if arg == "--create" { "create" } else { "push" };
            }
            "--yes" if !yes => yes = true,
            "-i" | "--interactive" if !interactive => interactive = true,
            _ => return Err(io::Error::other(HELP)),
        }
    }
    let reference = format!("refs/tags/{tag}");
    let commit = if action == "push" {
        reference.as_str()
    } else {
        "HEAD"
    };
    let target = git(&["rev-parse", "--short", &format!("{commit}^{{commit}}")])?;
    terminal::heading("Git tag");
    println!(
        "  Version  {tag}\n  Commit   {}",
        String::from_utf8_lossy(&target.stdout).trim()
    );
    let manifest = format!("{commit}:dist/{tag}/manifest.json");
    let exported = Command::new("git")
        .args(["cat-file", "-e", &manifest])
        .output()?
        .status
        .success();
    if !exported {
        if action == "preview" {
            println!("  Next     Export {tag} and commit dist/{tag} before creating the tag.");
            println!("Preview only: no Git changes.");
            return Ok(());
        }
        return Err(io::Error::other(format!(
            "Export and commit dist/{tag} first"
        )));
    }
    if action == "preview" {
        println!("Preview only: no Git changes.");
        return Ok(());
    }
    let prompt = if action == "create" {
        format!("Create annotated tag {tag} locally?")
    } else {
        format!("Push {tag} to origin?")
    };
    if !terminal::confirm(&prompt, yes, interactive)? {
        println!("Cancelled: no Git changes.");
        return Ok(());
    }
    if action == "create" {
        git(&["tag", "-a", &tag, "-m", &format!("Geo Catalog {tag}")])?;
        println!("[OK]  Created local tag {tag}");
    } else {
        git(&["push", "origin", &reference])?;
        println!("[OK]  Pushed {tag} to origin");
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
