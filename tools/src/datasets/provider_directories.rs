//! Curated pointers to official directories. No upstream provider rows are copied.

use super::{domains::Extension, geography::Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs::File,
    io,
    path::{Path, PathBuf},
};

pub(crate) const REPOSITORY_PATH: &str = "data/domains/domain-provider-directories.json";

pub fn snapshot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(REPOSITORY_PATH)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Directory {
    pub extension: String,
    source_url: String,
    source_label: String,
    checked_on: String,
}

/// Reject missing extension joins and duplicate links before any export is written.
pub fn read(domains: &[Extension]) -> Result<Vec<Directory>> {
    let known = domains
        .iter()
        .map(|domain| domain.name.as_str())
        .collect::<BTreeSet<_>>();
    let mut rows: Vec<Directory> = serde_json::from_reader(File::open(snapshot())?)?;
    let mut extensions = BTreeSet::new();
    for row in &rows {
        let host = row
            .source_url
            .strip_prefix("https://")
            .and_then(|url| url.split('/').next());
        if !known.contains(row.extension.as_str())
            || !extensions.insert(row.extension.as_str())
            || !host.is_some_and(|host| {
                host.contains('.')
                    && host
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-')
            })
            || row.source_url.chars().any(char::is_whitespace)
            || row.source_label.trim().is_empty()
            || !valid_date(&row.checked_on)
        {
            return Err(io::Error::other(format!(
                "Invalid provider directory for .{}",
                row.extension
            ))
            .into());
        }
    }
    rows.sort_by(|a, b| a.extension.cmp(&b.extension));
    Ok(rows)
}

fn valid_date(value: &str) -> bool {
    let [year, month, day]: [&str; 3] = match value.split('-').collect::<Vec<_>>().try_into() {
        Ok(parts) => parts,
        Err(_) => return false,
    };
    if year.len() != 4
        || month.len() != 2
        || day.len() != 2
        || ![year, month, day]
            .into_iter()
            .all(|part| part.bytes().all(|c| c.is_ascii_digit()))
    {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        year.parse::<u32>(),
        month.parse::<u32>(),
        day.parse::<u32>(),
    ) else {
        return false;
    };
    let limit = match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    };
    year > 0 && day > 0 && day <= limit
}
