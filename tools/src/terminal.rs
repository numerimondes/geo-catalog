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

/// Pin GitHub publication to a checked-out export whose bytes agree with the
/// committed manifest and VERSION, and verify origin has the same tag object.
#[allow(dead_code)]
pub fn verify_publish_tag(tag: &str, bundle: &std::path::Path) -> io::Result<()> {
    let reference = format!("refs/tags/{tag}");
    let (manifest, version) = committed_bundle(&reference, tag)?
        .ok_or_else(|| io::Error::other("The local tag has no committed export"))?;
    let local_version = match std::fs::read(bundle.join("VERSION")) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    if std::fs::read(bundle.join("manifest.json"))? != manifest || local_version != version {
        return Err(io::Error::other(
            "Local export differs from the committed tag",
        ));
    }
    let local = std::process::Command::new("git")
        .args(["rev-parse", "--verify", &reference])
        .output()?;
    let remote = std::process::Command::new("git")
        .args(["ls-remote", "--exit-code", "origin", &reference])
        .output()?;
    if !local.status.success()
        || !remote.status.success()
        || String::from_utf8_lossy(&remote.stdout)
            .split_whitespace()
            .next()
            != Some(String::from_utf8_lossy(&local.stdout).trim())
    {
        return Err(io::Error::other(
            "origin tag is missing or differs from the local tag",
        ));
    }
    Ok(())
}
