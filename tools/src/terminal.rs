//! Shared terminal conventions for the two independent Rust tools.
use std::{
    env,
    io::{self, IsTerminal, Write},
};

pub fn heading(title: &str) {
    if io::stdout().is_terminal()
        && env::var_os("NO_COLOR").is_none()
        && env::var("CLICOLOR").as_deref() != Ok("0")
        && env::var("TERM").as_deref() != Ok("dumb")
    {
        println!("\x1b[1;35m{title}\x1b[0m");
    } else {
        println!("{title}");
    }
}

/// Refuse write operations in non-interactive calls unless explicitly approved.
pub fn confirm(question: &str, yes: bool, interactive: bool) -> io::Result<bool> {
    if yes {
        return Ok(true);
    }
    if !interactive {
        return Err(io::Error::other(
            "Pass --yes to confirm, or -i for a prompt",
        ));
    }
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other(
            "Use --yes to confirm in non-interactive mode",
        ));
    }
    print!("{question} [y/N]: ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

/// Restrict versions to a safe path component and a conventional Git tag.
pub fn validate_tag(tag: &str) -> io::Result<()> {
    let parts: Vec<_> = tag.strip_prefix('v').unwrap_or("").split('.').collect();
    if parts.len() != 3
        || !parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_digit())
                && (p.len() == 1 || !p.starts_with('0'))
        })
    {
        return Err(io::Error::other("Use a release tag such as v0.1.0"));
    }
    Ok(())
}
