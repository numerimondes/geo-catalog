//! Audit gaps without pretending unknown values are known. A strict operation
//! reports every incomplete record before it writes exports or contacts GitHub.
use crate::{
    catalog::{Catalog, Result},
    workspace,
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
    let path = dir.join("missing-data.json");
    let mut file = BufWriter::new(fs::File::create(&path)?);
    serde_json::to_writer_pretty(&mut file, &audit)?;
    file.flush()?;
    println!(
        "  Strict audit: {} blocking records; {} advisory records\n  Report: {}",
        audit.blocking.len(),
        audit.advisory.len(),
        path.display()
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
