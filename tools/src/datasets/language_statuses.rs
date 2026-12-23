//! Independent ISO language type and Glottolog vitality/classification evidence.
use super::geography::{Language, Result};
use serde::Serialize;
use std::{collections::BTreeMap, io, path::Path};

pub const FILE: &str = "iso-639-3.tab";
pub const SOURCE: &str = "https://iso639-3.sil.org/code_tables/download_tables";
#[derive(Serialize)]
pub struct LanguageStatus {
    id: String,
    source: &'static str,
    source_language_code: String,
    language_code: Option<String>,
    language_type: Option<&'static str>,
    scope: Option<&'static str>,
    vitality: Option<String>,
    classification: Option<Vec<String>>,
}
fn column(header: &csv::StringRecord, name: &str) -> Result<usize> {
    Ok(header
        .iter()
        .position(|v| v == name)
        .ok_or_else(|| io::Error::other(format!("Missing column {name}")))?)
}
pub fn read(source: &Path, languages: &[Language]) -> Result<Vec<LanguageStatus>> {
    let mut codes = BTreeMap::new();
    for lang in languages {
        codes.insert(lang.code.as_str(), lang.code.as_str());
        codes.insert(lang.iso639_3.as_str(), lang.code.as_str());
    }
    let mut output = BTreeMap::new();
    let language_key = |v: &str| codes.get(v).map(|code| (*code).to_owned());
    let mut iso = csv::ReaderBuilder::new()
        .delimiter(b'\t')
        .from_path(source.join(FILE))?;
    let header = iso.headers()?.clone();
    let (id, kind, scope) = (
        column(&header, "Id")?,
        column(&header, "Language_Type")?,
        column(&header, "Scope")?,
    );
    for row in iso.records() {
        let row = row?;
        let kind = match &row[kind] {
            "L" => "living",
            "E" => "extinct",
            "A" => "ancient",
            "H" => "historical",
            "C" => "constructed",
            "S" => "special",
            _ => return Err(io::Error::other("Unknown ISO language type").into()),
        };
        let scope = match &row[scope] {
            "I" => "individual",
            "M" => "macrolanguage",
            "S" => "special",
            _ => return Err(io::Error::other("Unknown ISO language scope").into()),
        };
        let key = format!("iso639-3:{}", &row[id]);
        output.insert(
            key.clone(),
            LanguageStatus {
                id: key,
                source: "iso639-3",
                source_language_code: row[id].to_owned(),
                language_code: language_key(&row[id]),
                language_type: Some(kind),
                scope: Some(scope),
                vitality: None,
                classification: None,
            },
        );
    }
    let mut glottolog = csv::Reader::from_path(source.join("glottolog-languages.csv"))?;
    let header = glottolog.headers()?.clone();
    let (id, iso, level) = (
        column(&header, "ID")?,
        column(&header, "ISO639P3code")?,
        column(&header, "Level")?,
    );
    let mut glotto_codes = BTreeMap::new();
    for row in glottolog.records() {
        let row = row?;
        if matches!(&row[level], "language" | "dialect") {
            glotto_codes.insert(row[id].to_owned(), language_key(&row[iso]));
        }
    }
    let mut values = csv::Reader::from_path(source.join("glottolog-values.csv"))?;
    let header = values.headers()?.clone();
    let (id, param, code, value) = (
        column(&header, "Language_ID")?,
        column(&header, "Parameter_ID")?,
        column(&header, "Code_ID")?,
        column(&header, "Value")?,
    );
    for row in values.records() {
        let row = row?;
        if !matches!(&row[param], "aes" | "classification") {
            continue;
        }
        let Some(language_code) = glotto_codes.get(&row[id]) else {
            continue;
        };
        let key = format!("glottolog:{}", &row[id]);
        let status = output.entry(key.clone()).or_insert_with(|| LanguageStatus {
            id: key,
            source: "glottolog",
            source_language_code: row[id].to_owned(),
            language_code: language_code.clone(),
            language_type: None,
            scope: None,
            vitality: None,
            classification: None,
        });
        if &row[param] == "aes" {
            status.vitality = row[code].strip_prefix("aes-").map(str::to_owned);
        } else {
            status.classification = Some(
                row[value]
                    .split('/')
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned)
                    .collect(),
            );
        }
    }
    Ok(output.into_values().collect())
}
