//! Fail-closed checks of the exact bytes used to generate a candidate release.
use crate::datasets::{geography::Result, provider_directories, telephony};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

const MAX_BYTES: u64 = 1_073_741_824;
const PARALLEL: usize = 3;

struct Input {
    path: PathBuf,
    url: String,
}

enum Outcome {
    Matched(u64),
    Different { local: u64, online: u64 },
}

fn digest(reader: impl Read) -> io::Result<([u8; 32], u64)> {
    let mut reader = reader.take(MAX_BYTES + 1);
    let mut sha = Sha256::new();
    let mut size = 0;
    let mut buf = [0; 65_536];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > MAX_BYTES {
            return Err(io::Error::other(
                "source exceeds the 1 GiB verification limit",
            ));
        }
        sha.update(&buf[..n]);
    }
    Ok((sha.finalize().into(), size))
}

fn check(input: &Input) -> io::Result<Outcome> {
    let (local_hash, local) = digest(File::open(&input.path)?)?;
    let mut curl = Command::new("curl")
        .args([
            "-q",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--max-redirs",
            "4",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "15",
            "--max-time",
            "300",
            "--max-filesize",
            "1073741824",
        ])
        .arg(&input.url)
        .stdout(Stdio::piped())
        .spawn()?;
    let result = curl
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("curl pipe unavailable"))
        .and_then(digest);
    if result.is_err() {
        let _ = curl.kill();
    }
    let status = curl.wait()?;
    let (remote_hash, online) = result?;
    if !status.success() {
        return Err(io::Error::other(format!(
            "upstream download did not complete successfully ({status})"
        )));
    }
    Ok(if local == online && local_hash == remote_hash {
        Outcome::Matched(local)
    } else {
        Outcome::Different { local, online }
    })
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    file: String,
    kind: Kind,
    url: Option<String>,
    since: Option<String>,
    #[serde(default)]
    per_locale: bool,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Input,
    Telephony,
    Curated,
}

fn version(tag: &str) -> io::Result<[u64; 3]> {
    let mut values = [0; 3];
    let mut parts = tag.strip_prefix('v').unwrap_or_default().split('.');
    for value in &mut values {
        *value = parts
            .next()
            .filter(|part| {
                !part.is_empty()
                    && (part.len() == 1 || !part.starts_with('0'))
                    && part.bytes().all(|byte| byte.is_ascii_digit())
            })
            .and_then(|part| part.parse().ok())
            .ok_or_else(|| io::Error::other("invalid source-registry tag"))?;
    }
    if parts.next().is_some() {
        return Err(io::Error::other("invalid source-registry tag"));
    }
    Ok(values)
}

fn simple_file(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn official_https(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    if url
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return false;
    }
    let Some((host, path)) = rest.split_once('/') else {
        return false;
    };
    host.contains('.')
        && !path.is_empty()
        && !path.contains(['{', '}'])
        && host.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        && host.as_bytes().last().is_some_and(u8::is_ascii_alphabetic)
}

type Sources = BTreeMap<String, (Kind, Option<String>)>;

fn expanded_sources(locales: &[String], tag: &str) -> Result<Sources> {
    let registry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/upstream-sources.json");
    let entries: Vec<Entry> = serde_json::from_reader(File::open(registry)?)?;
    let release = version(tag)?;
    let mut mappings = BTreeMap::new();
    for entry in entries {
        if let Some(since) = &entry.since {
            if release < version(since)? {
                continue;
            }
        }
        let locale_values: Vec<&str> = if entry.per_locale {
            if !entry.file.contains("{locale}")
                || !entry
                    .url
                    .as_ref()
                    .is_some_and(|url| url.contains("{locale}"))
            {
                return Err(
                    io::Error::other("incomplete locale template in source registry").into(),
                );
            }
            locales.iter().map(String::as_str).collect()
        } else {
            vec![""]
        };
        for locale in locale_values {
            if entry.per_locale
                && (!(2..=3).contains(&locale.len())
                    || !locale.bytes().all(|b| b.is_ascii_lowercase()))
            {
                return Err(io::Error::other("invalid source locale").into());
            }
            let file = if entry.per_locale {
                entry.file.replace("{locale}", locale)
            } else {
                entry.file.clone()
            };
            if !simple_file(&file) {
                return Err(io::Error::other(format!("invalid source basename: {file}")).into());
            }
            if matches!(entry.kind, Kind::Curated) {
                if entry.url.is_some()
                    || provider_directories::snapshot()
                        .file_name()
                        .and_then(|name| name.to_str())
                        != Some(file.as_str())
                    || mappings.insert(file.clone(), (entry.kind, None)).is_some()
                {
                    return Err(io::Error::other(format!(
                        "invalid or duplicate offline source: {file}"
                    ))
                    .into());
                }
                continue;
            }
            let url = entry
                .url
                .as_deref()
                .ok_or_else(|| io::Error::other(format!("upstream URL missing for {file}")))?;
            let url = if entry.per_locale {
                url.replace("{locale}", locale)
            } else {
                url.to_owned()
            };
            let url = if matches!(entry.kind, Kind::Telephony) {
                url.replace("{version}", telephony::VERSION)
            } else {
                url
            };
            if !official_https(&url) {
                return Err(
                    io::Error::other(format!("invalid HTTPS source URL for {file}")).into(),
                );
            }
            if matches!(entry.kind, Kind::Telephony)
                && telephony::snapshot()
                    .file_name()
                    .and_then(|name| name.to_str())
                    != Some(file.as_str())
            {
                return Err(
                    io::Error::other(format!("invalid pinned telephony source: {file}")).into(),
                );
            }
            if mappings
                .insert(file.clone(), (entry.kind, Some(url)))
                .is_some()
            {
                return Err(io::Error::other(format!("duplicate upstream source: {file}")).into());
            }
        }
    }
    Ok(mappings)
}

/// Exact fetch URLs recorded with the exported dataset provenance. None marks a
/// curated input. Expansion is independent of the generated source manifest.
pub(crate) fn upstream_urls(
    locales: &[String],
    tag: &str,
) -> Result<BTreeMap<String, Option<String>>> {
    Ok(expanded_sources(locales, tag)?
        .into_iter()
        .map(|(file, (_, url))| (file, url))
        .collect())
}

fn configured_inputs(source: &Path, locales: &[String], tag: &str) -> Result<Vec<Input>> {
    let mut mappings = expanded_sources(locales, tag)?;
    let mut inputs = Vec::new();
    for entry in super::export::source_manifest(source, locales, tag)? {
        let file = entry["file"]["path"]
            .as_str()
            .ok_or_else(|| io::Error::other("source manifest is missing a filename"))?;
        let provenance = entry["source"]
            .as_str()
            .ok_or_else(|| io::Error::other("source manifest is missing provenance"))?;
        let Some((kind, url)) = mappings.remove(file) else {
            return Err(io::Error::other(format!(
                "unexpected or duplicate manifest source: {file}"
            ))
            .into());
        };
        if let Some(recorded) = entry.get("upstream_url") {
            if *recorded != serde_json::to_value(&url)? {
                return Err(io::Error::other(format!(
                    "manifest upstream URL disagrees with source registry: {file}"
                ))
                .into());
            }
        }
        let path = match kind {
            Kind::Input => source.join(file),
            Kind::Telephony if provenance == telephony::SOURCE => telephony::snapshot(),
            Kind::Curated if provenance == format!("data/{file}") => {
                println!(
                    "  curated offline: {}",
                    provider_directories::REPOSITORY_PATH
                );
                continue;
            }
            _ => {
                return Err(
                    io::Error::other(format!("invalid manifest provenance: {file}")).into(),
                );
            }
        };
        if !provenance.starts_with("https://") {
            return Err(io::Error::other(format!("non-network provenance for {file}")).into());
        }
        let url =
            url.ok_or_else(|| io::Error::other(format!("upstream URL missing for {file}")))?;
        inputs.push(Input { path, url });
    }
    if !mappings.is_empty() {
        return Err(io::Error::other(format!(
            "registered sources missing from manifest: {:?}",
            mappings.keys().collect::<Vec<_>>()
        ))
        .into());
    }
    Ok(inputs)
}

pub(crate) fn verify(source: &Path, locales: &[String], tag: &str) -> Result<()> {
    let inputs = configured_inputs(source, locales, tag)?;

    let mut failed = 0;
    for batch in inputs.chunks(PARALLEL) {
        thread::scope(|scope| {
            let handles: Vec<_> = batch
                .iter()
                .map(|input| scope.spawn(move || check(input)))
                .collect();
            for (input, handle) in batch.iter().zip(handles) {
                match handle.join() {
                    Ok(Ok(Outcome::Matched(bytes))) => println!(
                        "  matched: {} ({bytes} bytes) — {}",
                        input.path.display(),
                        input.url
                    ),
                    Ok(Ok(Outcome::Different { local, online })) => {
                        eprintln!(
                            "  different: {} (local {local}, online {online} bytes; full SHA-256 comparison) — {}",
                            input.path.display(),
                            input.url
                        );
                        failed += 1;
                    }
                    Ok(Err(error)) => {
                        eprintln!(
                            "  unreachable or unreadable: {} — {} — {error}",
                            input.path.display(),
                            input.url
                        );
                        failed += 1;
                    }
                    Err(_) => {
                        eprintln!(
                            "  verification failed: {} — {}",
                            input.path.display(),
                            input.url
                        );
                        failed += 1;
                    }
                }
            }
        });
    }
    if failed != 0 {
        return Err(io::Error::other(format!("Live verification blocked: {failed} source(s) changed or could not be verified. No input was overwritten.")).into());
    }
    Ok(())
}
