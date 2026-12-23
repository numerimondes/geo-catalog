//! Country-language evidence from the existing CLDR and Glottolog snapshots.
//! Neither a country association nor a population estimate establishes an
//! individual visitor's language. Keep source records distinct and unmodified.
use super::geography::{Country, Language, Result, attr};
use quick_xml::{Reader, events::Event};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
};

#[derive(Debug, Serialize)]
pub struct TerritoryLanguage {
    pub id: String,
    pub source: &'static str,
    pub source_territory_code: String,
    pub country_code: Option<String>,
    pub source_language_tag: String,
    pub language_code: Option<String>,
    pub source_glottocode: Option<String>,
    pub source_language_name: Option<String>,
    pub source_level: Option<String>,
    pub source_category: Option<String>,
    pub official_status: Option<String>,
    pub population_percent: Option<f64>,
    pub literacy_percent: Option<f64>,
    pub writing_percent: Option<f64>,
    pub source_references: Option<String>,
}

pub fn required(tag: &str) -> bool {
    let version: Vec<_> = tag
        .trim_start_matches('v')
        .split('.')
        .filter_map(|part| part.parse::<u64>().ok())
        .collect();
    matches!(version.as_slice(), [a,b,c] if (*a,*b,*c) >= (0,2,2))
}

fn percent(value: Option<String>) -> Result<Option<f64>> {
    value
        .map(|value| {
            let n: f64 = value.parse()?;
            if !(0.0..=100.0).contains(&n) {
                return Err(
                    io::Error::other(format!("Invalid language percentage: {value}")).into(),
                );
            }
            Ok(n)
        })
        .transpose()
}

pub fn read(
    source: &Path,
    countries: &[Country],
    languages: &[Language],
) -> Result<Vec<TerritoryLanguage>> {
    let countries: BTreeSet<_> = countries.iter().map(|v| v.code.as_str()).collect();
    let mut codes = BTreeMap::new();
    for language in languages {
        codes.insert(language.code.as_str(), language.code.as_str());
        codes.insert(language.iso639_3.as_str(), language.code.as_str());
    }
    let country_key = |code: &str| countries.contains(code).then(|| code.to_owned());
    let language_key = |tag: &str| {
        codes
            .get(tag.split(['_', '-']).next().unwrap_or(tag))
            .map(|v| (*v).to_owned())
    };
    let mut output = BTreeMap::<String, TerritoryLanguage>::new();
    let xml = fs::read_to_string(source.join("cldr-supplementalData.xml"))?;
    let mut reader = Reader::from_str(&xml);
    let mut in_info = false;
    let mut territory = None;
    loop {
        match reader.read_event()? {
            Event::Start(e) if e.name().as_ref() == "territoryInfo" => in_info = true,
            Event::End(e) if e.name().as_ref() == "territoryInfo" => in_info = false,
            Event::Start(e) if in_info && e.name().as_ref() == "territory" => {
                territory = attr(&e, "type")?
            }
            Event::End(e) if e.name().as_ref() == "territory" => territory = None,
            Event::Start(e) | Event::Empty(e)
                if in_info && e.name().as_ref() == "languagePopulation" =>
            {
                let area = territory
                    .as_ref()
                    .ok_or_else(|| io::Error::other("Missing territory"))?;
                let tag =
                    attr(&e, "type")?.ok_or_else(|| io::Error::other("Missing language tag"))?;
                let id = format!("cldr:{area}:{tag}");
                let status = attr(&e, "officialStatus")?;
                if status.as_deref().is_some_and(|s| {
                    !matches!(
                        s,
                        "official" | "de_facto_official" | "official_regional" | "recognized"
                    )
                }) {
                    return Err(io::Error::other(format!("Unknown CLDR status {status:?}")).into());
                }
                let row = TerritoryLanguage {
                    id: id.clone(),
                    source: "cldr",
                    source_territory_code: area.clone(),
                    country_code: country_key(area),
                    language_code: language_key(&tag),
                    source_language_tag: tag,
                    source_glottocode: None,
                    source_language_name: None,
                    source_level: None,
                    source_category: None,
                    official_status: status,
                    population_percent: percent(attr(&e, "populationPercent")?)?,
                    literacy_percent: percent(attr(&e, "literacyPercent")?)?,
                    writing_percent: percent(attr(&e, "writingPercent")?)?,
                    source_references: attr(&e, "references")?,
                };
                if output.insert(id, row).is_some() {
                    return Err(io::Error::other("Duplicate CLDR territory language").into());
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut categories = BTreeMap::new();
    let mut values = csv::Reader::from_path(source.join("glottolog-values.csv"))?;
    let header = values.headers()?.clone();
    let col = |name: &str| {
        header
            .iter()
            .position(|v| v == name)
            .ok_or_else(|| io::Error::other(format!("Missing Glottolog column {name}")))
    };
    let (id, parameter, value) = (col("Language_ID")?, col("Parameter_ID")?, col("Value")?);
    for row in values.records() {
        let row = row?;
        if &row[parameter] == "category" {
            categories.insert(row[id].to_owned(), row[value].to_owned());
        }
    }
    let mut csv = csv::Reader::from_path(source.join("glottolog-languages.csv"))?;
    let fields = csv.headers()?.clone();
    let column = |name: &str| {
        fields
            .iter()
            .position(|v| v == name)
            .ok_or_else(|| io::Error::other(format!("Missing Glottolog column {name}")))
    };
    let (id, iso, level, areas) = (
        column("ID")?,
        column("ISO639P3code")?,
        column("Level")?,
        column("Countries")?,
    );
    let name = column("Name")?;
    for row in csv.records() {
        let row = row?;
        if !matches!(&row[level], "language" | "dialect") {
            continue;
        }
        for area in row[areas].split(';').filter(|v| !v.is_empty()) {
            let tag = if row[iso].is_empty() {
                &row[id]
            } else {
                &row[iso]
            };
            let key = format!("glottolog:{area}:{}", &row[id]);
            let item = TerritoryLanguage {
                id: key.clone(),
                source: "glottolog",
                source_territory_code: area.to_owned(),
                country_code: country_key(area),
                source_language_tag: tag.to_owned(),
                language_code: language_key(tag),
                source_glottocode: Some(row[id].to_owned()),
                source_language_name: Some(row[name].to_owned()),
                source_level: Some(row[level].to_owned()),
                source_category: categories.get(&row[id]).cloned(),
                official_status: None,
                population_percent: None,
                literacy_percent: None,
                writing_percent: None,
                source_references: Some(format!(
                    "https://glottolog.org/resource/languoid/id/{}",
                    &row[id]
                )),
            };
            if output.insert(key, item).is_some() {
                return Err(io::Error::other("Duplicate Glottolog country language").into());
            }
        }
    }
    if output.is_empty() {
        return Err(io::Error::other("Empty territory language catalogue").into());
    }
    Ok(output.into_values().collect())
}
