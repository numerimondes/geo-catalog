//! Fail-closed checks of the exact bytes used to generate a candidate release.
use crate::cli::display::{console_eprintln as eprintln, console_println as println};
use crate::cli::terminal::{paint, Tone};
use crate::datasets::{geography::Result, provider_directories, telephony};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const MAX_BYTES: u64 = 1_073_741_824;
const PARALLEL: usize = 3;
const AGENT: &str = "Geo-Catalog (+https://github.com/numerimondes/geo-catalog)";

struct Input {
    path: PathBuf,
    url: String,
    rolling: bool,
}

enum Outcome {
    Matched(u64),
    Different {
        local: u64,
        online: u64,
        proof: &'static str,
    },
}

fn digest(reader: impl Read) -> io::Result<([u8; 32], u64)> {
    digest_into(reader, io::sink())
}

fn digest_into(reader: impl Read, mut writer: impl Write) -> io::Result<([u8; 32], u64)> {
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
        writer.write_all(&buf[..n])?;
    }
    writer.flush()?;
    Ok((sha.finalize().into(), size))
}

fn check(
    input: &Input,
    staged: Option<&Path>,
    changed: impl Fn(&'static str),
) -> io::Result<Outcome> {
    changed("download and compare SHA-256");
    let local = match File::open(&input.path) {
        Ok(file) => Some(digest(file)?),
        Err(error)
            if error.kind() == io::ErrorKind::NotFound && staged.is_some() && input.rolling =>
        {
            None
        }
        Err(error) => return Err(error),
    };
    let output = if let Some(directory) = staged.filter(|_| input.rolling) {
        let name = input
            .path
            .file_name()
            .ok_or_else(|| io::Error::other("source is missing its basename"))?;
        Some(
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(directory.join(name))?,
        )
    } else {
        None
    };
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
            "--user-agent",
            AGENT,
            "--header",
            "Accept-Encoding: identity",
            "--max-filesize",
            "1073741824",
        ])
        .arg(&input.url)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let result = curl
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("curl pipe unavailable"))
        .and_then(|pipe| match output {
            Some(file) => digest_into(pipe, io::BufWriter::new(file)),
            None => digest(pipe),
        });
    if result.is_err() {
        let _ = curl.kill();
    }
    let response = curl.wait_with_output()?;
    let (remote_hash, online) = result?;
    if !response.status.success() {
        return Err(io::Error::other(format!(
            "download incomplete ({}): {}",
            response.status,
            String::from_utf8_lossy(&response.stderr).trim()
        )));
    }
    Ok(if local == Some((remote_hash, online)) {
        Outcome::Matched(online)
    } else {
        Outcome::Different {
            local: local.map_or(0, |(_, size)| size),
            online,
            proof: if local.is_none() {
                "missing local source"
            } else {
                "downloaded SHA-256"
            },
        }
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
    assessment: super::source_assessment::Assessment,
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

type Sources = BTreeMap<String, (Kind, Option<String>, super::source_assessment::Assessment)>;

fn expanded_sources(locales: &[String], tag: &str) -> Result<Sources> {
    let registry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/upstream-sources.json");
    let entries: Vec<Entry> = serde_json::from_reader(File::open(registry)?)?;
    let release = version(tag)?;
    let mut mappings = BTreeMap::new();
    for entry in entries {
        entry.assessment.validate()?;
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
                    || mappings.insert(file.clone(), (entry.kind, None, entry.assessment.clone())).is_some()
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
                .insert(file.clone(), (entry.kind, Some(url), entry.assessment.clone()))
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
        .map(|(file, (_, url, _))| (file, url))
        .collect())
}

pub(crate) fn upstream_assessments(locales:&[String],tag:&str)->Result<BTreeMap<String,super::source_assessment::Assessment>>{
    Ok(expanded_sources(locales,tag)?.into_iter().map(|(file,(_,_,assessment))|(file,assessment)).collect())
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
        let Some((kind, url, _)) = mappings.remove(file) else {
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
            Kind::Curated if provenance == provider_directories::REPOSITORY_PATH => {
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
        inputs.push(Input {
            path,
            url,
            rolling: matches!(kind, Kind::Input),
        });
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

/// Initial download requires no local rolling input or generated manifest.
fn bootstrap_inputs(source: &Path, locales: &[String], tag: &str) -> Result<Vec<Input>> {
    let mut inputs = Vec::new();
    for (file, (kind, url, _)) in expanded_sources(locales, tag)? {
        let path = match kind {
            Kind::Input => source.join(&file),
            Kind::Telephony => telephony::snapshot(),
            Kind::Curated => {
                File::open(provider_directories::snapshot())?;
                println!(
                    "  curated offline: {}",
                    provider_directories::REPOSITORY_PATH
                );
                continue;
            }
        };
        let url =
            url.ok_or_else(|| io::Error::other(format!("upstream URL missing for {file}")))?;
        inputs.push(Input {
            path,
            url,
            rolling: matches!(kind, Kind::Input),
        });
    }
    Ok(inputs)
}

enum Progress {
    Stage(usize, &'static str),
    Done(usize, io::Result<Outcome>),
}

/// Put source names on the wire before waiting, show which operations remain
/// active, and print completions in order of arrival rather than list order.
pub(crate) fn refresh(
    source: &Path,
    staged_sources: &Path,
    locales: &[String],
    tag: &str,
) -> Result<bool> {
    let inputs = bootstrap_inputs(source, locales, tag)?;
    fs::create_dir(staged_sources)?;
    let result = (|| -> Result<bool> {
        if !process(&inputs, Some(staged_sources))? && source.join("snapshot-date.txt").is_file() {
            return Ok(false);
        }
        let marker = "snapshot-date.txt";
        configured_inputs(staged_sources, locales, tag)?;
        match fs::copy(source.join(marker), staged_sources.join(marker)) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        Ok(true)
    })();
    if !matches!(result, Ok(true)) {
        fs::remove_dir_all(staged_sources)?;
    }
    result
}

fn process(inputs: &[Input], staged: Option<&Path>) -> Result<bool> {
    let mut any_changed = false;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let total = inputs.len();
    let mut completed = 0;
    println!("  Source checks: {total} total, up to {PARALLEL} in parallel.");
    for (batch_index, batch) in inputs.chunks(PARALLEL).enumerate() {
        let (failures, changes) = thread::scope(|scope| {
            let (send, receive) = mpsc::channel();
            let mut current = vec![Some(("connect", Instant::now())); batch.len()];
            let mut failures = 0;
            let mut changes = false;
            for (i, input) in batch.iter().enumerate() {
                let send = send.clone();
                scope.spawn(move || {
                    let result = check(input, staged, |stage| {
                        let _ = send.send(Progress::Stage(i, stage));
                    });
                    let _ = send.send(Progress::Done(i, result));
                });
            }
            drop(send);
            while current.iter().any(Option::is_some) {
                match receive.recv_timeout(Duration::from_secs(4)) {
                    Ok(Progress::Stage(i, stage)) => {
                        current[i] = Some((stage, Instant::now()));
                        let path = batch[i].path.strip_prefix(&root).unwrap_or(&batch[i].path);
                        let number = batch_index * PARALLEL + i + 1;
                        println!(
                            "    {} [source {number}/{total}] {}: {stage}",
                            paint(Tone::Accent, "[..]"),
                            path.display()
                        );
                    }
                    Ok(Progress::Done(i, result)) => {
                        current[i] = None;
                        completed += 1;
                        let remaining = total - completed;
                        let input = &batch[i];
                        let path = input.path.strip_prefix(&root).unwrap_or(&input.path);
                        match result {
                            Ok(Outcome::Matched(bytes)) => println!(
                                "    {} [{completed}/{total}, {remaining} left] {}: identical SHA-256 ({bytes} bytes)",
                                paint(Tone::Success, "[OK]"),
                                path.display()
                            ),
                            Ok(Outcome::Different {
                                local,
                                online,
                                proof,
                            }) => {
                                if staged.is_some() && input.rolling {
                                    println!(
                                        "    {} [{completed}/{total}, {remaining} left] {}: updated in stage ({local} -> {online} bytes)",
                                        paint(Tone::Success, "[OK]"),
                                        path.display()
                                    );
                                    changes = true;
                                    continue;
                                }
                                eprintln!(
                                    "    {} [{completed}/{total}, {remaining} left] {}: changed ({proof}; local {local}, online {online} bytes)",
                                    paint(Tone::Warning, "[FAIL]"),
                                    path.display()
                                );
                                failures += 1;
                            }
                            Err(error) => {
                                eprintln!(
                                    "    {} [{completed}/{total}, {remaining} left] {}: {error} | {}",
                                    paint(Tone::Warning, "[FAIL]"),
                                    path.display(),
                                    input.url
                                );
                                failures += 1;
                            }
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        for (i, task) in current.iter().enumerate() {
                            if let Some((stage, time)) = task {
                                let path =
                                    batch[i].path.strip_prefix(&root).unwrap_or(&batch[i].path);
                                println!(
                                    "      [source {}/{total}; {completed}/{total} done] {}: {stage} ({}s)",
                                    batch_index * PARALLEL + i + 1,
                                    path.display(),
                                    time.elapsed().as_secs()
                                );
                            }
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        failures += current.iter().filter(|stage| stage.is_some()).count();
                        break;
                    }
                }
            }
            (failures, changes)
        });
        any_changed |= changes;
        if failures != 0 {
            return Err(io::Error::other(format!("Release stopped: {failures} source(s) changed or could not be verified. Remaining batches were not checked. No input was overwritten.")).into());
        }
    }
    println!("  Source checks complete: {completed}/{total}.");
    Ok(any_changed)
}

#[cfg(test)]
mod tests {
    use super::upstream_urls;

    #[test]
    fn publisher_urls_come_from_the_registry_and_are_not_applied_to_curated_data() {
        let urls = upstream_urls(&["en".into()], "v0.2.1").unwrap();
        assert!(urls["cities500.zip"]
            .as_deref()
            .unwrap()
            .starts_with("https://"));
        assert!(urls["cldr-en.xml"]
            .as_deref()
            .unwrap()
            .ends_with("/main/en.xml"));
        assert!(urls["PhoneNumberMetadata.xml"]
            .as_deref()
            .unwrap()
            .contains("/v9.0.45/"));
        assert_eq!(urls["domain-provider-directories.json"], None);
    }
}
