//! Typed counterpart to providers.schema.json. Structural checks are offline;
//! live checks are explicit and never contact people or send credentials.
use super::geography::Result;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    process::Command,
};

pub const REGISTRY: &[u8] = include_bytes!("../../../providers.json");
pub const SCHEMA: &[u8] = include_bytes!("../../../providers.schema.json");

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Status {
    Active,
    Inactive,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Provider {
    name: String,
    status: Status,
    contacts: BTreeMap<String, String>,
    base_url: String,
    requires_api_key: bool,
}

fn https(value: &str) -> bool {
    value.strip_prefix("https://").is_some_and(|rest| {
        let host = rest.split('/').next().unwrap_or_default();
        !host.is_empty()
            && !host.contains('@')
            && !host.starts_with('.')
            && !value
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    })
}
fn contact(value: &str) -> bool {
    https(value)
        || value.strip_prefix("mailto:").is_some_and(|mail| {
            mail.split_once('@')
                .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && !b.contains('@'))
                && !mail.chars().any(|c| c.is_whitespace() || c.is_control())
        })
}
fn parse(bytes: &[u8]) -> Result<Vec<Provider>> {
    let providers: Vec<Provider> = serde_json::from_slice(bytes)?;
    let mut names = BTreeSet::new();
    let mut active = false;
    for p in &providers {
        if p.name.trim().is_empty()
            || p.name.chars().count() > 120
            || !names.insert(p.name.to_lowercase())
            || !https(&p.base_url)
            || !p.contacts.contains_key("support")
            || p.contacts.iter().any(|(key, val)| {
                key.is_empty()
                    || !key.as_bytes()[0].is_ascii_lowercase()
                    || !key
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                    || !contact(val)
            })
        {
            return Err(
                io::Error::other(format!("Invalid or duplicate provider: {}", p.name)).into(),
            );
        }
        active |= p.status == Status::Active;
    }
    if !active {
        return Err(io::Error::other("At least one active provider is required").into());
    }
    Ok(providers)
}
pub fn validate() -> Result<()> {
    let _ = parse(REGISTRY)?;
    let _: serde_json::Value = serde_json::from_slice(SCHEMA)?;
    Ok(())
}

fn get(url: &str) -> Result<Vec<u8>> {
    let output = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--max-time",
            "20",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
            "16777216",
            url,
        ])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "Unreachable {url}: {}",
            String::from_utf8_lossy(&output.stderr)
        ))
        .into());
    }
    Ok(output.stdout)
}
pub fn run(tag: Option<&str>) -> Result<()> {
    validate()?;
    let providers = parse(REGISTRY)?;
    println!("Provider registry: structure and unique names verified.");
    for provider in providers {
        if provider.status == Status::Inactive {
            println!("  {}: inactive, no network checks", provider.name);
            continue;
        }
        let Some(tag) = tag else {
            println!("  {}: active (offline validation)", provider.name);
            continue;
        };
        crate::cli::terminal::validate_tag(tag)?;
        if provider.requires_api_key {
            println!(
                "  {}: active; requires API key; authenticated reachability not verified",
                provider.name
            );
            continue;
        }
        // Previously published tags used committed dist files.
        let url =
            if provider.name == "GitHub" && !crate::datasets::territory_languages::required(tag) {
                let repo = provider
                    .base_url
                    .strip_prefix("https://github.com/")
                    .and_then(|v| v.strip_suffix("/releases/download"))
                    .ok_or_else(|| io::Error::other("Invalid GitHub release provider base"))?;
                format!("https://raw.githubusercontent.com/{repo}/{tag}/dist/manifest.json")
            } else {
                format!(
                    "{}/{tag}/manifest.json",
                    provider.base_url.trim_end_matches('/')
                )
            };
        let manifest: serde_json::Value = serde_json::from_slice(&get(&url)?)?;
        if manifest["tag"].as_str() != Some(tag) {
            return Err(
                io::Error::other(format!("Wrong release manifest from {}", provider.name)).into(),
            );
        }
        for (kind, url) in &provider.contacts {
            if https(url) {
                get(url)?;
                println!("  {} {kind}: accessible", provider.name);
            } else {
                println!(
                    "  {} {kind}: address syntax checked; ownership not verified",
                    provider.name
                );
            }
        }
        println!("  {}: release {tag} reachable", provider.name);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_is_valid() {
        validate().unwrap();
    }
    #[test]
    fn rejects_duplicate_names_and_insecure_urls() {
        let mut v: serde_json::Value = serde_json::from_slice(REGISTRY).unwrap();
        v[1]["name"] = v[0]["name"].clone();
        assert!(parse(&serde_json::to_vec(&v).unwrap()).is_err());
        v[1]["name"] = "Other".into();
        v[0]["base_url"] = "http://example.com".into();
        assert!(parse(&serde_json::to_vec(&v).unwrap()).is_err());
    }
}
