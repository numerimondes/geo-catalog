//! Normalize factual fields from the official IANA root-zone snapshot.
//! Source bytes, registry manager details and contact details are never exported.

use crate::datasets::geography::{Country, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{self, BufReader},
    path::Path,
};

pub const FILE: &str = "iana-tlds.json";
pub const SOURCE: &str = "https://data.iana.org/TLD/v1/tlds.json";
const SCHEMA: &str = "https://data.iana.org/TLD/v1/tlds-schema.json";
const REGISTRY: &str = "https://www.iana.org/domains/root/db";

#[derive(Deserialize)]
struct Root {
    meta: Meta,
    domains: Vec<SourceDomain>,
}

#[derive(Deserialize)]
struct Meta {
    generated: String,
    source: String,
    schema: String,
    specversion: u64,
}

#[derive(Deserialize)]
struct SourceDomain {
    name: String,
    ulabel: Option<String>,
    status: String,
    #[serde(rename = "type")]
    kind: String,
    iso3166_code: Option<String>,
}

#[derive(Serialize)]
pub struct Extension {
    pub name: String,
    pub unicode_label: Option<String>,
    pub kind: String,
    pub country_code: Option<String>,
}

pub struct Extensions {
    pub rows: Vec<Extension>,
    pub generated: String,
}

pub fn required(tag: &str) -> bool {
    let mut version = tag
        .trim_start_matches('v')
        .split('.')
        .filter_map(|part| part.parse::<u64>().ok());
    matches!((version.next(), version.next(), version.next()), (Some(a),Some(b),Some(c)) if (a,b,c) >= (0,2,1))
}

pub fn read(path: &Path, countries: &[Country]) -> Result<Extensions> {
    let known: BTreeSet<_> = countries
        .iter()
        .map(|country| country.code.as_str())
        .collect();
    normalize(
        serde_json::from_reader(BufReader::new(File::open(path)?))?,
        &known,
    )
}

fn normalize(root: Root, known: &BTreeSet<&str>) -> Result<Extensions> {
    if root.meta.source != REGISTRY
        || root.meta.schema != SCHEMA
        || root.meta.specversion != 1
        || root
            .meta
            .generated
            .get(..10)
            .is_none_or(|date| crate::validate_snapshot(date).is_err())
    {
        return Err(io::Error::other("Unexpected IANA root-zone metadata").into());
    }
    let mut domains = BTreeMap::new();
    for row in root
        .domains
        .into_iter()
        .filter(|row| row.status == "active")
    {
        if !(1..=63).contains(&row.name.len())
            || row.name.starts_with('-')
            || row.name.ends_with('-')
            || !row
                .name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || !matches!(
                row.kind.as_str(),
                "generic" | "country-code" | "special-use" | "test"
            )
        {
            return Err(
                io::Error::other(format!("Invalid active IANA domain: {}", row.name)).into(),
            );
        }
        let country_code = if row.kind == "country-code" {
            let code = if let Some(iso) = row.iso3166_code {
                Some(iso)
            } else if row.name == "uk" {
                // IANA's exceptionally reserved .uk country-code label; this catalogue uses ISO GB.
                Some("GB".to_owned())
            } else if row.name.len() == 2 && row.name.bytes().all(|b| b.is_ascii_lowercase()) {
                Some(row.name.to_ascii_uppercase())
            } else {
                None
            };
            code.filter(|code| known.contains(code.as_str()))
        } else {
            None
        };
        let entry = Extension {
            name: row.name.clone(),
            unicode_label: row.ulabel,
            kind: row.kind,
            country_code,
        };
        if domains.insert(row.name, entry).is_some() {
            return Err(io::Error::other("Duplicate active IANA extension").into());
        }
    }
    if !domains.contains_key("com") || !domains.contains_key("ma") {
        return Err(io::Error::other("IANA snapshot lacks expected active root delegates").into());
    }
    Ok(Extensions {
        rows: domains.into_values().collect(),
        generated: root.meta.generated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires GEO_TEST_IANA_SNAPSHOT pointing to an actual downloaded IANA JSON"]
    fn iana_snapshot_has_generic_and_country_code_rows() {
        let root = serde_json::from_reader(BufReader::new(
            File::open(std::env::var_os("GEO_TEST_IANA_SNAPSHOT").unwrap()).unwrap(),
        ))
        .unwrap();
        let ext = normalize(root, &BTreeSet::from(["MA", "GB", "US"])).unwrap();
        let get = |name| ext.rows.iter().find(|row| row.name == name).unwrap();
        assert!(ext.rows.len() > 1000);
        assert_eq!(get("ma").country_code.as_deref(), Some("MA"));
        assert_eq!(get("uk").country_code.as_deref(), Some("GB"));
        assert_eq!(get("com").kind, "generic");
        assert_eq!(get("com").country_code, None);
        assert_eq!(get("xn--mgbc0a9azcg").country_code.as_deref(), Some("MA"));
        assert_eq!(
            get("xn--mgbc0a9azcg").unicode_label.as_deref(),
            Some("المغرب")
        );
    }
}
