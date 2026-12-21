//! Collect official census calendars; collection dates and census dates never
//! stand in for each other. A failed refresh cannot replace a good snapshot.
use crate::{catalog::Result, census_index, terminal, workspace};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, BufReader},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Deserialize, Serialize)]
struct Registry {
    sources: Vec<Source>,
    official_releases: Vec<Value>,
}
#[derive(Deserialize, Serialize)]
struct Source {
    id: String,
    publisher: String,
    url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    mirrors: Vec<String>,
    country_code: Option<String>,
}
#[derive(Serialize)]
struct CensusRow {
    country_code: Option<String>,
    source_name: String,
    latest_observed: Option<String>,
    next_announced: Option<String>,
}

pub fn run(mut args: impl Iterator<Item = String>) -> Result<()> {
    let (mut refresh, mut write_registry) = (false, false);
    for arg in args.by_ref() {
        match arg.as_str() {
            "--refresh" => refresh = true,
            "--write-registry" => write_registry = true,
            _ => {
                return Err(io::Error::other("Use calendar [--refresh] [--write-registry]").into());
            }
        }
    }
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/census-sources.json");
    let registry: Registry = serde_json::from_reader(File::open(config)?)?;
    let root = workspace::scratch().join("census");
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let mut ids = BTreeSet::new();
    let mut failures = Vec::new();
    terminal::heading("Census source calendar");
    for source in &registry.sources {
        if source.id.is_empty()
            || !source
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'-')
            || !ids.insert(&source.id)
            || !source.url.starts_with("https://")
            || source
                .mirrors
                .iter()
                .any(|url| !url.starts_with("https://"))
        {
            return Err(io::Error::other("Invalid census source configuration").into());
        }
        let state = read_state(&root, &source.id)?;
        if refresh {
            match fetch(&root, source, &state, now) {
                Ok(changed) => println!(
                    "  {}: checked ({})",
                    source.publisher,
                    if changed { "new snapshot" } else { "unchanged" }
                ),
                Err(error) => {
                    eprintln!("  {}: {error}", source.publisher);
                    failures.push(source.id.as_str());
                }
            }
        } else {
            println!(
                "  {}: {}",
                source.publisher,
                state["status"].as_str().unwrap_or("not checked")
            );
        }
    }
    if refresh || write_registry {
        let states: Vec<Value> = registry
            .sources
            .iter()
            .map(|source| read_state(&root, &source.id))
            .collect::<Result<_>>()?;
        let report = json!({"official_releases":registry.official_releases,"sources":states});
        fs::create_dir_all(&root)?;
        write_json(&root.join("calendar.json"), &report)?;
        println!("  Calendar  {}", root.join("calendar.json").display());
        if failures.is_empty() {
            let index = census_index::build(&states, &registry.official_releases)?;
            if write_registry {
                let path = census_index::data_file("census-countries.json");
                write_json(&path, &index)?;
                println!("  World registry  {}", path.display());
            } else {
                write_json(&root.join("census-countries.json"), &index)?;
            }
        }
    } else {
        for released in &registry.official_releases {
            println!(
                "  {}: census {}, results published {}; next census: {}",
                released["country_code"].as_str().unwrap_or("?"),
                released["reference_date"].as_str().unwrap_or("?"),
                released["published_on"].as_str().unwrap_or("?"),
                released["next_announced"]
                    .as_str()
                    .unwrap_or("not announced"),
            );
        }
        println!("  Run with --refresh to check the official sources.");
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "Refresh failed for {}; previous snapshots retained",
            failures.join(", ")
        ))
        .into())
    }
}

fn read_state(root: &Path, id: &str) -> Result<Value> {
    match File::open(root.join(format!("{id}.json"))) {
        Ok(file) => Ok(serde_json::from_reader(BufReader::new(file))?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            Ok(json!({"id":id,"status":"not_checked"}))
        }
        Err(error) => Err(error.into()),
    }
}

fn fetch(root: &Path, source: &Source, state: &Value, now: u64) -> Result<bool> {
    let dir = workspace::allocate("census-download")?;
    let pending = dir.join("source.html");
    let result = (|| -> Result<bool> {
        let (resolved_url, via_proxy) = download(source, &pending)?;
        let data = fs::read(&pending)?;
        let page = std::str::from_utf8(&data)?;
        let digest = format!("{:x}", Sha256::digest(&data));
        let changed = state["sha256"].as_str() != Some(&digest);
        let observations = match source.id.as_str() {
            "unsd-census" => serde_json::to_value(unsd(page)?)?,
            "unsd-offices" => serde_json::to_value(census_index::national_offices(page, text)?)?,
            "hcp-rgph" => {
                if !page.contains("RGPH 2024") || !page.contains("3974") {
                    return Err(io::Error::other("Unexpected HCP source page").into());
                }
                // Track changes to the index; publication dates in the registry
                // are reviewable facts, not dates inferred from altered HTML.
                Value::Null
            }
            _ => return Err(io::Error::other("No census importer registered").into()),
        };
        fs::create_dir_all(root)?;
        let snapshot = root.join(format!("{}-{digest}.html", source.id));
        if !snapshot.exists() {
            fs::rename(&pending, &snapshot)?;
        }
        let output = json!({"id":source.id,"publisher":source.publisher,"url":source.url,"resolved_url":resolved_url,"via_proxy":via_proxy,
            "country_code":source.country_code,"status":"checked","checked_at_unix":now,
            "sha256":digest,
            "content_changed":changed,"observations":observations});
        write_json(&root.join(format!("{}.json", source.id)), &output)?;
        Ok(changed)
    })();
    let _ = fs::remove_dir_all(dir);
    result
}

/// Retry transient failures, then try publisher-owned mirrors. An optional
/// operator-provided proxy is used only after direct HTTPS attempts have failed.
fn download(source: &Source, output: &Path) -> Result<(String, bool)> {
    let urls = std::iter::once(&source.url).chain(&source.mirrors);
    let proxy = std::env::var_os("GEO_CATALOG_HTTPS_PROXY").filter(|v| !v.is_empty());
    for via_proxy in [false, true] {
        if via_proxy && proxy.is_none() {
            continue;
        }
        for url in urls.clone() {
            let mut curl = Command::new("curl");
            curl.args([
                "--fail",
                "--silent",
                "--show-error",
                "--location",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--connect-timeout",
                "5",
                "--max-time",
                "12",
                "--retry",
                "2",
                "--retry-delay",
                "1",
                "--retry-max-time",
                "18",
                "--retry-all-errors",
                "--max-filesize",
                "5000000",
                "--output",
            ])
            .arg(output)
            .args(["--noproxy", if via_proxy { "" } else { "*" }])
            .arg(url);
            if via_proxy {
                // Set it only on the curl process, not on the command line or in
                // the persisted report (an operator proxy may use credentials).
                let proxy = proxy
                    .as_ref()
                    .ok_or_else(|| io::Error::other("Proxy is not configured"))?;
                curl.env("https_proxy", proxy).env("HTTPS_PROXY", proxy);
            }
            if curl.status()?.success() {
                return Ok((url.to_owned(), via_proxy));
            }
        }
    }
    Err(io::Error::other("Could not download official source after retries").into())
}

fn write_json(path: &Path, document: &Value) -> Result<()> {
    let staging = workspace::allocate("census-state")?;
    let result = (|| -> Result<()> {
        let temp: PathBuf = staging.join("calendar.json");
        serde_json::to_writer_pretty(File::create(&temp)?, document)?;
        fs::rename(temp, path)?;
        Ok(())
    })();
    let _ = fs::remove_dir_all(staging);
    result
}

/// The UN source distinguishes elapsed census rounds from announcements. Keep
/// its date expressions verbatim (including ranges and year-only announcements).
/// Exact-name ISO matches are safe; unresolved variants remain visibly unmapped.
fn unsd(page: &str) -> Result<Vec<CensusRow>> {
    let codes = census_index::country_codes()?;
    let mut result = Vec::new();
    for row in page.split("<div class=\"row\">").skip(1) {
        let cols: Vec<_> = row
            .split("<div class=\"col-md-2\"")
            .skip(1)
            .take(6)
            .filter_map(|part| part.split_once('>')?.1.split_once("</div>"))
            .map(|(cell, _)| text(cell))
            .collect();
        if cols.len() != 6 || cols[0].is_empty() || cols[0].contains("Countries or areas") {
            continue;
        }
        let value = |s: &str| {
            let s = s.trim().trim_matches(['(', ')']);
            (!matches!(s, "" | "-" | "..." | "…")).then(|| s.to_owned())
        };
        let latest_observed = cols[1..=5]
            .iter()
            .rev()
            .filter(|s| !s.trim_start().starts_with('('))
            .find_map(|s| value(s));
        let next_announced = cols[5]
            .trim_start()
            .starts_with('(')
            .then(|| value(&cols[5]))
            .flatten();
        result.push(CensusRow {
            country_code: census_index::code(&codes, &cols[0]).cloned(),
            source_name: cols[0].clone(),
            latest_observed,
            next_announced,
        });
    }
    if result.len() < 150
        || !result.iter().any(|r| {
            r.country_code.as_deref() == Some("MA")
                && r.latest_observed
                    .as_deref()
                    .is_some_and(|date| date.contains("2024"))
        })
    {
        return Err(io::Error::other(
            "UN census layout changed or rows are missing; previous data retained",
        )
        .into());
    }
    Ok(result)
}

fn text(html: &str) -> String {
    let mut plain = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => plain.push(c),
            _ => {}
        }
    }
    plain
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&eacute;", "é")
        .replace("&ocirc;", "ô")
        .replace("&ccedil;", "ç")
        .replace("&egrave;", "è")
        .replace("&atilde;", "ã")
        .replace("&#39;", "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
