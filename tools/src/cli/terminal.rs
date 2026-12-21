//! Shared terminal conventions for the two independent Rust tools.
use std::{
    env,
    io::{self, IsTerminal, Write},
};

/// ANSI styling is kept separate from printable (ASCII) CLI labels.
pub enum Tone {
    Title,
    Accent,
    Success,
    Warning,
}

pub fn paint(tone: Tone, text: &str) -> String {
    if io::stdout().is_terminal()
        && env::var_os("NO_COLOR").is_none()
        && env::var("CLICOLOR").as_deref() != Ok("0")
        && env::var("TERM").as_deref() != Ok("dumb")
    {
        let ansi = match tone {
            Tone::Title => "1;35",
            Tone::Accent => "36",
            Tone::Success => "32",
            Tone::Warning => "33",
        };
        format!("\x1b[{ansi}m{text}\x1b[0m")
    } else {
        text.to_owned()
    }
}

pub fn heading(title: &str) {
    println!("{}", paint(Tone::Title, title));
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
    print!("  {} [y/N]: ", paint(Tone::Warning, question));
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

/// Verify the exact identity of an export. Only legacy nested bundles may omit VERSION.
pub fn verify_bundle_identity(
    manifest: &[u8],
    version: Option<&[u8]>,
    tag: &str,
    flat: bool,
) -> io::Result<()> {
    let root: serde_json::Value = serde_json::from_slice(manifest)?;
    if root["schema_version"] != 1 || root["tag"].as_str() != Some(tag) {
        return Err(io::Error::other(
            "Manifest and requested tag differ or the schema is unsupported",
        ));
    }
    if (flat || version.is_some()) && version != Some(format!("{tag}\n").as_bytes()) {
        return Err(io::Error::other(
            "VERSION must contain the exact requested tag followed by one newline",
        ));
    }
    Ok(())
}

fn git_blob(reference: &str, path: &str) -> io::Result<Option<Vec<u8>>> {
    let output = std::process::Command::new("git")
        .args(["show", &format!("{reference}:{path}")])
        .output()?;
    Ok(output.status.success().then_some(output.stdout))
}

/// Read a committed bundle. A partial flat layout is an error, never a fallback.
pub fn committed_bundle(
    reference: &str,
    tag: &str,
) -> io::Result<Option<(Vec<u8>, Option<Vec<u8>>)>> {
    let manifest = git_blob(reference, "dist/manifest.json")?;
    let version = git_blob(reference, "dist/VERSION")?;
    if manifest.is_some() || version.is_some() {
        let manifest = manifest
            .ok_or_else(|| io::Error::other("Committed dist/VERSION has no manifest.json"))?;
        verify_bundle_identity(&manifest, version.as_deref(), tag, true)?;
        return Ok(Some((manifest, version)));
    }
    let Some(manifest) = git_blob(reference, &format!("dist/{tag}/manifest.json"))? else {
        return Ok(None);
    };
    let version = git_blob(reference, &format!("dist/{tag}/VERSION"))?;
    verify_bundle_identity(&manifest, version.as_deref(), tag, false)?;
    Ok(Some((manifest, version)))
}
