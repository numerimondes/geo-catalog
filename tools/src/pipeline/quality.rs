//! Audit gaps without pretending unknown values are known. A strict operation
//! reports every incomplete record before it writes exports or contacts GitHub.
use crate::cli::display::console_println as println;
use crate::{
    cli::workspace,
    datasets::geography::{Catalog, Result},
};
use serde::Serialize;
use serde_json::Value;
use std::{
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::Path,
};

#[derive(Default, Serialize)]
struct Audit {
    blocking: Vec<Gap>,
    advisory: Vec<Gap>,
}

#[derive(Serialize)]
struct Gap {
    dataset: &'static str,
    key: String,
    fields: Vec<String>,
}

const DATASETS: [&str; 6] = [
    "worlds",
    "continents",
    "countries",
    "regions",
    "cities",
    "languages",
];

/// Run the same rules on fresh data and on already-generated release files.
pub fn export(catalog: &Catalog, locales: &[String]) -> Result<()> {
    let mut audit = Audit::default();
    scan(&mut audit, "worlds", &catalog.worlds, locales)?;
    scan(&mut audit, "continents", &catalog.continents, locales)?;
    scan(&mut audit, "countries", &catalog.countries, locales)?;
    scan(&mut audit, "regions", &catalog.regions, locales)?;
    scan(&mut audit, "cities", &catalog.cities, locales)?;
    scan(&mut audit, "languages", &catalog.languages, locales)?;
    finish(audit)
}

pub fn release(path: &Path) -> Result<()> {
    let manifest: Value = serde_json::from_reader(File::open(path.join("manifest.json"))?)?;
    let locales: Vec<String> =
        serde_json::from_value(manifest["locales"].clone()).map_err(|_| {
            io::Error::other(
                "The manifest has no requested locales; re-export before strict release",
            )
        })?;
    if locales.is_empty() {
        return Err(io::Error::other("The manifest has no requested locales").into());
    }
    let mut audit = Audit::default();
    for dataset in DATASETS {
        let rows: Vec<Value> = serde_json::from_reader(io::BufReader::new(File::open(
            path.join(format!("{dataset}.json")),
        )?))?;
        if rows.is_empty() {
            audit.blocking.push(Gap {
                dataset,
                key: "*".into(),
                fields: vec!["rows".into()],
            });
        }
        for row in rows {
            check(&mut audit, dataset, &row, &locales);
        }
    }
    finish(audit)
}

fn scan<T: Serialize>(
    audit: &mut Audit,
    dataset: &'static str,
    rows: &[T],
    locales: &[String],
) -> Result<()> {
    for row in rows {
        check(audit, dataset, &serde_json::to_value(row)?, locales);
    }
    Ok(())
}

fn check(audit: &mut Audit, dataset: &'static str, row: &Value, locales: &[String]) {
    let key = match dataset {
        "worlds" | "cities" | "regions" => &row["id"],
        _ => &row["code"],
    };
    let key = key
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| key.to_string());
    let mut required = Vec::new();
    let mut optional = Vec::new();
    if key == "null" || key.trim().is_empty() {
        required.push("identifier".into());
    }
    for locale in locales {
        if row["label"][locale]
            .as_str()
            .is_none_or(|label| label.trim().is_empty())
        {
            required.push(format!("label.{locale}"));
        }
    }
    let links: &[&str] = match dataset {
        "continents" => &["world_id"],
        "countries" => &["continent_code", "code3"],
        "regions" | "cities" => &["country_code"],
        "languages" => &["iso639_3"],
        _ => &[],
    };
    for link in links {
        if row[*link].as_str().is_none_or(|s| s.trim().is_empty()) {
            required.push((*link).into());
        }
    }
    if dataset == "countries" {
        let code = &row["calling_code"];
        if code.is_null() {
            optional.push("calling_code".into());
        } else if !code
            .as_str()
            .is_some_and(crate::datasets::telephony::is_calling_code)
        {
            required.push("calling_code".into());
        }
    }
    if dataset == "cities" {
        if !row["population"].as_u64().is_some_and(|p| p > 0) {
            required.push("population".into());
        }
        if !row["latitude"]
            .as_f64()
            .is_some_and(|v| (-90.0..=90.0).contains(&v))
        {
            required.push("latitude".into());
        }
        if !row["longitude"]
            .as_f64()
            .is_some_and(|v| (-180.0..=180.0).contains(&v))
        {
            required.push("longitude".into());
        }
        // A city need not have an admin1 match, and an unobserved language
        // classification is not evidence of absence. Keep these separate.
        if row["region_id"].is_null() {
            optional.push("region_id".into());
        }
    }
    if dataset == "languages" {
        optional.extend(
            ["spoken", "written", "signed"]
                .into_iter()
                .filter(|field| row[*field].is_null())
                .map(str::to_owned),
        );
    }
    if !required.is_empty() {
        audit.blocking.push(Gap {
            dataset,
            key: key.clone(),
            fields: required,
        });
    }
    if !optional.is_empty() {
        audit.advisory.push(Gap {
            dataset,
            key,
            fields: optional,
        });
    }
}

fn finish(audit: Audit) -> Result<()> {
    let dir = workspace::allocate("quality")?;
    write_report(audit, &dir)
}

fn write_report(audit: Audit, dir: &Path) -> Result<()> {
    let path = dir.join("missing-data.json");
    let mut file = BufWriter::new(fs::File::create(&path)?);
    serde_json::to_writer_pretty(&mut file, &audit)?;
    file.flush()?;
    println!(
        "  Strict audit: {} blocking records; {} advisory records\n    Report: {}",
        audit.blocking.len(),
        audit.advisory.len(),
        workspace::display_path(&path).display()
    );
    for gap in audit.blocking.iter().take(6) {
        println!("  {} / {}: {}", gap.dataset, gap.key, gap.fields.join(", "));
    }
    if audit.blocking.is_empty() {
        Ok(())
    } else {
        Err(io::Error::other("Strict mode blocked this operation: required data is missing").into())
    }
}

#[derive(serde::Deserialize)]
struct Place {
    #[serde(default)]
    id: Option<i64>,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    country_code: Option<String>,
    #[serde(default)]
    region_id: Option<i64>,
    #[serde(default)]
    calling_code: Option<String>,
    label: std::collections::BTreeMap<String, String>,
}

/// The TBR location-selector contract is narrower than complete demographic
/// publication: it requires a real display label and stable parent keys, not
/// translations in every language or a population figure. A null region means
/// the source did not link that city to an admin-1 subdivision.
pub fn recruitment(path: &Path) -> Result<()> {
    recruitment_with_report(path, None)
}

pub fn recruitment_with_report(path: &Path, report_dir: Option<&Path>) -> Result<()> {
    use std::collections::{BTreeMap, BTreeSet};
    let manifest: Value = serde_json::from_reader(File::open(path.join("manifest.json"))?)?;
    let mut audit = Audit::default();
    let mut countries = BTreeSet::new();
    let mut regions = BTreeMap::new();
    let mut cities = BTreeSet::new();
    for name in ["countries", "regions", "cities"] {
        let rows: Vec<Place> = serde_json::from_reader(io::BufReader::new(File::open(
            path.join(format!("{name}.json")),
        )?))?;
        let declared = manifest["datasets"]
            .as_array()
            .and_then(|assets| assets.iter().find(|asset| asset["key"] == name))
            .and_then(|asset| asset["rows"].as_u64());
        if rows.is_empty() || declared != Some(rows.len() as u64) {
            audit.blocking.push(Gap {
                dataset: name,
                key: "*".into(),
                fields: vec!["manifest.rows".into()],
            });
        }
        for row in &rows {
            let mut fields = Vec::new();
            if !row.label.values().any(|s| !s.trim().is_empty()) {
                fields.push("source_label".into());
            }
            let mut key = row.id.map_or_else(|| "null".into(), |id| id.to_string());
            if name == "countries" {
                key = row.code.as_deref().unwrap_or("null").to_owned();
                if key.len() != 2
                    || !key.bytes().all(|b| b.is_ascii_uppercase())
                    || !countries.insert(key.clone())
                {
                    fields.push("code".into());
                }
                if row
                    .calling_code
                    .as_deref()
                    .is_some_and(|code| !crate::datasets::telephony::is_calling_code(code))
                {
                    fields.push("calling_code".into());
                }
            } else {
                let cc = row.country_code.as_deref().unwrap_or_default();
                if !countries.contains(cc) {
                    fields.push("country_code".into());
                }
                let id = row.id.unwrap_or_default();
                let unique = if name == "regions" {
                    regions.insert(id, cc.to_owned()).is_none()
                } else {
                    cities.insert(id)
                };
                if id <= 0 || !unique {
                    fields.push("id".into());
                }
                if name == "cities"
                    && row
                        .region_id
                        .is_some_and(|id| regions.get(&id).map(String::as_str) != Some(cc))
                {
                    fields.push("region_id".into());
                }
            }
            if !fields.is_empty() {
                audit.blocking.push(Gap {
                    dataset: name,
                    key,
                    fields,
                });
            }
        }
    }
    match report_dir {
        Some(dir) => write_report(audit, dir),
        None => finish(audit),
    }
}
