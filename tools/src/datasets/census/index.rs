//! Link census rows and office listings to the catalogue without guessing
//! dates or conflating subnational observations with a national census.
use crate::{cli::workspace, datasets::geography::Result};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
};

pub fn data_file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../data/census")
        .join(name)
}

fn country_names() -> Result<BTreeMap<String, String>> {
    let mut names = BTreeMap::new();
    for line in BufReader::new(File::open(workspace::sources().join("countryInfo.txt"))?).lines() {
        let line = line?;
        if line.starts_with('#') {
            continue;
        }
        let fields: Vec<_> = line.split('\t').collect();
        if fields.len() > 4 && fields[0].len() == 2 {
            names.insert(fields[0].to_owned(), fields[4].to_owned());
        }
    }
    if names.len() < 240 {
        return Err(io::Error::other("Incomplete GeoNames country list").into());
    }
    Ok(names)
}

pub fn country_codes() -> Result<BTreeMap<String, String>> {
    let names = country_names()?;
    let mut codes: BTreeMap<String, String> = names
        .iter()
        .map(|(code, label)| (label.clone(), code.clone()))
        .collect();
    let aliases: Value =
        serde_json::from_reader(File::open(data_file("census-country-aliases.json"))?)?;
    let aliases: BTreeMap<String, String> = serde_json::from_value(aliases["aliases"].clone())?;
    for (label, code) in aliases {
        if !names.contains_key(&code) {
            return Err(io::Error::other(format!("Invalid census country code: {code}")).into());
        }
        codes.insert(label, code);
    }
    Ok(codes)
}

/// Remove numbered source footnotes from the match key only; preserve the raw
/// source label in every exported observation for traceability.
pub fn code<'a>(codes: &'a BTreeMap<String, String>, name: &str) -> Option<&'a String> {
    let mut label = name.trim();
    while let Some((prefix, suffix)) = label.rsplit_once(" (") {
        if suffix
            .strip_suffix(')')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        {
            label = prefix;
        } else {
            break;
        }
    }
    codes.get(label)
}

/// Use only the national offices actually linked by the UN directory. The
/// links identify offices, not verified census-specific publication endpoints.
pub fn national_offices(page: &str, text: impl Fn(&str) -> String) -> Result<Vec<Value>> {
    let codes = country_codes()?;
    let mut result = Vec::new();
    // Commented-out listings are historical markup, not active recommendations.
    let mut visible = String::new();
    let mut rest = page;
    while let Some((head, comment)) = rest.split_once("<!--") {
        visible.push_str(head);
        let Some((_, tail)) = comment.split_once("-->") else {
            break;
        };
        rest = tail;
    }
    visible.push_str(rest);
    for item in visible.split("<li class=\"leaf\">").skip(1) {
        let item = item.split("</li>").next().unwrap_or_default();
        let Some((_, label)) = item.split_once("<strong>") else {
            continue;
        };
        let Some((label, links)) = label.split_once("</strong>") else {
            continue;
        };
        let label = text(label);
        for link in links.split("<a ").skip(1) {
            let Some((attributes, contents)) = link.split_once('>') else {
                continue;
            };
            let Some((_, href)) = attributes.split_once("href=\"") else {
                continue;
            };
            let Some((href, _)) = href.split_once('"') else {
                continue;
            };
            if !(href.starts_with("https://") || href.starts_with("http://")) {
                continue;
            }
            let office = text(contents.split("</a>").next().unwrap_or_default());
            if !office.is_empty() {
                result.push(json!({"country_code":code(&codes,&label),"source_name":label,"office":office,"url":href.replace("&amp;", "&")}));
            }
        }
    }
    if result.len() < 150 {
        return Err(io::Error::other("UN statistics office directory changed layout").into());
    }
    Ok(result)
}

/// The country index covers every catalogue key. Missing UN observations and
/// national links remain empty, rather than inheriting a neighbouring entry.
pub fn build(states: &[Value], official: &[Value]) -> Result<Value> {
    let value = |id: &str| states.iter().find(|v| v["id"] == id);
    let dates = value("unsd-census").and_then(|v| v["observations"].as_array());
    let offices = value("unsd-offices").and_then(|v| v["observations"].as_array());
    let (Some(dates), Some(offices)) = (dates, offices) else {
        return Err(io::Error::other(
            "The UN calendar and office directory must both be collected first",
        )
        .into());
    };
    let mut countries = Vec::new();
    for (code, label) in country_names()? {
        let observations: Vec<_> = dates.iter().filter(|v| v["country_code"] == code).collect();
        let national_offices: Vec<_> = offices
            .iter()
            .filter(|v| v["country_code"] == code)
            .collect();
        let official_releases: Vec<_> = official
            .iter()
            .filter(|v| v["country_code"] == code)
            .collect();
        countries.push(json!({"country_code":code,"label":{"en":label},
            "global_source":"unsd-census","calendar_status":if observations.is_empty() {"not_listed"} else {"listed"},
            "calendar":observations,"national_statistical_offices":national_offices,
            "official_releases":official_releases}));
    }
    Ok(json!({"schema_version":1,"sources":{
        "unsd-census":"https://unstats.un.org/unsd/demographic-social/census/censusdates/",
        "unsd-offices":"https://unstats.un.org/home/nso_sites/",
        "country_codes":"https://download.geonames.org/export/dump/countryInfo.txt",
        "aliases":"census-country-aliases.json"},
        "countries":countries,
        "unmatched_calendar_rows":dates.iter().filter(|v|v["country_code"].is_null()).collect::<Vec<_>>(),
        "unmatched_national_offices":offices.iter().filter(|v|v["country_code"].is_null()).collect::<Vec<_>>() }))
}
