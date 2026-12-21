//! Normalize external reference files before the exporter sees a single row.
//!
//! The module owns source interpretation, not deployment. External identifiers are
//! kept verbatim so artifacts can be joined even when downloaded separately.
//! Unknown regions and unconfirmed language usages stay unknown instead of
//! fabricating an association or interpreting missing data as a negative.

use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, BufRead, BufReader},
    path::Path,
};
use zip::ZipArchive;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub type Label = BTreeMap<String, String>;

pub const GEONAMES: &str = "https://download.geonames.org/export/dump/";
pub const GLOTTOLOG: &str = "https://github.com/glottolog/glottolog-cldf/tree/master/cldf";
pub const CLDR: &str = "https://github.com/unicode-org/cldr/tree/main/common";

#[derive(Serialize)]
pub struct World {
    pub id: String,
    pub label: Label,
}
#[derive(Serialize)]
pub struct Continent {
    pub code: String,
    pub world_id: String,
    pub label: Label,
}
#[derive(Serialize)]
pub struct Country {
    pub code: String,
    pub code3: String,
    pub geoname_id: i64,
    pub continent_code: String,
    pub calling_code: Option<String>,
    pub label: Label,
}
#[derive(Serialize)]
pub struct Region {
    pub id: i64,
    pub code: String,
    pub country_code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_country_code: Option<String>,
    pub label: Label,
}
#[derive(Serialize)]
pub struct City {
    pub id: i64,
    pub country_code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_country_code: Option<String>,
    pub region_id: Option<i64>,
    pub latitude: f64,
    pub longitude: f64,
    pub population: u64,
    pub label: Label,
}
#[derive(Serialize)]
pub struct Language {
    pub code: String,
    pub iso639_3: String,
    pub label: Label,
    pub scripts: BTreeSet<String>,
    pub spoken: Option<bool>,
    pub written: Option<bool>,
    pub signed: Option<bool>,
}
#[derive(Serialize)]
pub struct Catalog {
    pub worlds: Vec<World>,
    pub continents: Vec<Continent>,
    pub countries: Vec<Country>,
    pub regions: Vec<Region>,
    pub cities: Vec<City>,
    pub languages: Vec<Language>,
}

impl Catalog {
    /// Join countries, regions and cities through source keys; reject duplicate
    /// identifiers and invalid coordinates before producing any artifact.
    pub fn read(source: &Path, locales: &[String]) -> Result<Self> {
        let worlds = vec![World {
            id: "earth".into(),
            label: names(["Earth", "Terre", "الأرض", "כדור הארץ"]),
        }];
        let continents: Vec<_> = [
            ("AF", ["Africa", "Afrique", "أفريقيا", "אפריקה"]),
            (
                "AN",
                [
                    "Antarctica",
                    "Antarctique",
                    "القارة القطبية الجنوبية",
                    "אנטארקטיקה",
                ],
            ),
            ("AS", ["Asia", "Asie", "آسيا", "אסיה"]),
            ("EU", ["Europe", "Europe", "أوروبا", "אירופה"]),
            (
                "NA",
                [
                    "North America",
                    "Amérique du Nord",
                    "أمريكا الشمالية",
                    "אמריקה הצפונית",
                ],
            ),
            ("OC", ["Oceania", "Océanie", "أوقيانوسيا", "אוקיאניה"]),
            (
                "SA",
                [
                    "South America",
                    "Amérique du Sud",
                    "أمريكا الجنوبية",
                    "אמריקה הדרומית",
                ],
            ),
        ]
        .into_iter()
        .map(|(code, labels)| Continent {
            code: code.into(),
            world_id: "earth".into(),
            label: names(labels),
        })
        .collect();
        let calling_codes = crate::datasets::telephony::read_calling_codes(
            &crate::datasets::telephony::snapshot(),
        )?;
        let mut countries = BTreeMap::<String, Country>::new();
        rows(
            BufReader::new(File::open(source.join("countryInfo.txt"))?),
            |r| {
                let code = field(r, 0)?;
                let alpha3 = field(r, 1)?;
                let continent = field(r, 8)?;
                if !code.bytes().all(|b| b.is_ascii_uppercase())
                    || code.len() != 2
                    || alpha3.len() != 3
                    || !alpha3.bytes().all(|b| b.is_ascii_uppercase())
                    || !continents.iter().any(|v| v.code == continent)
                {
                    return Err(invalid(format!("Invalid country: {code}")).into());
                }
                let raw_id = field(r, 16)?;
                put(
                    &mut countries,
                    code.into(),
                    Country {
                        code: code.into(),
                        code3: alpha3.into(),
                        geoname_id: if raw_id.is_empty() {
                            0
                        } else {
                            raw_id.parse()?
                        },
                        continent_code: continent.into(),
                        calling_code: calling_codes.get(code).cloned(),
                        label: one_name("en", field(r, 4)?),
                    },
                )
            },
        )?;
        let mut regions = BTreeMap::new();
        let mut region_codes = BTreeMap::<String, i64>::new();
        rows(
            BufReader::new(File::open(source.join("admin1CodesASCII.txt"))?),
            |r| {
                let code = field(r, 0)?;
                let (country, _) = code
                    .split_once('.')
                    .ok_or_else(|| invalid("Malformed subdivision code"))?;
                if !countries.contains_key(country) {
                    return Ok(());
                }
                let id = field(r, 3)?.parse()?;
                put(&mut region_codes, code.into(), id)?;
                put(
                    &mut regions,
                    id,
                    Region {
                        id,
                        code: code.into(),
                        country_code: country.into(),
                        source_country_code: None,
                        label: one_name("und", field(r, 1)?),
                    },
                )
            },
        )?;
        let mut cities = BTreeMap::new();
        archive(source, "cities500.zip", "cities500.txt", |r| {
            let country = field(r, 8)?;
            if !countries.contains_key(country) {
                return Ok(());
            }
            let id = field(r, 0)?.parse()?;
            let latitude = field(r, 4)?.parse()?;
            let longitude = field(r, 5)?.parse()?;
            if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
                return Err(invalid(format!("Invalid coordinates for {id}")).into());
            }
            let region = format!("{country}.{}", field(r, 10)?);
            put(
                &mut cities,
                id,
                City {
                    id,
                    country_code: country.into(),
                    source_country_code: None,
                    region_id: region_codes.get(&region).copied(),
                    latitude,
                    longitude,
                    population: field(r, 14)?.parse()?,
                    label: one_name("und", field(r, 1)?),
                },
            )
        })?;
        let known: BTreeSet<i64> = countries
            .values()
            .map(|p| p.geoname_id)
            .chain(regions.keys().copied())
            .chain(cities.keys().copied())
            .collect();
        // Rank aliases consistently across runs. Prefer current, preferred names;
        // the source row identifier breaks otherwise indistinguishable ties.
        let mut preferred = BTreeMap::<(i64, String), ((bool, bool, i64), String)>::new();
        archive(
            source,
            "alternateNamesV2.zip",
            "alternateNamesV2.txt",
            |r| {
                if r.len() < 8
                    || !locales.iter().any(|lang| lang == r[2])
                    || r[6] == "1"
                    || r[7] == "1"
                {
                    return Ok(());
                }
                let id = r[1].parse()?;
                let name = r[3].trim();
                if !known.contains(&id) || name.is_empty() {
                    return Ok(());
                }
                let score = (r[4] == "1", r[5] != "1", -r[0].parse::<i64>()?);
                let key = (id, r[2].into());
                if preferred.get(&key).is_none_or(|old| score > old.0) {
                    preferred.insert(key, (score, name.into()));
                }
                Ok(())
            },
        )?;
        let mut translations = BTreeMap::<i64, Label>::new();
        for ((id, locale), (_, label)) in preferred {
            translations.entry(id).or_default().insert(locale, label);
        }
        let merge = |id, label: &mut Label| {
            if let Some(localized) = translations.get(&id) {
                for (locale, text) in localized {
                    label.entry(locale.clone()).or_insert_with(|| text.clone());
                }
            }
        };
        for entry in countries.values_mut() {
            merge(entry.geoname_id, &mut entry.label);
        }
        for entry in regions.values_mut() {
            merge(entry.id, &mut entry.label);
        }
        for entry in cities.values_mut() {
            merge(entry.id, &mut entry.label);
        }

        apply_publication_view(&mut countries, &mut regions, &mut cities)?;
        let languages = languages(source, locales)?;
        if countries.is_empty() || regions.is_empty() || cities.is_empty() || languages.is_empty() {
            return Err(invalid("A required dataset is empty").into());
        }
        Ok(Self {
            worlds,
            continents,
            countries: countries.into_values().collect(),
            regions: regions.into_values().collect(),
            cities: cities.into_values().collect(),
            languages,
        })
    }
}

pub(crate) const GROUPED_SOURCE: &str = "EH";
pub(crate) const GROUPED_DESTINATION: &str = "MA";
pub(crate) const REGION_EVIDENCE: &str = "https://www.hcp.ma/file/246713/#page=16";
pub(crate) const REVIEWED_REGIONS: [(i64, i64); 2] = [(2463447, 11281886), (2462881, 11281885)];

/// Project the public catalogue hierarchy after source normalization. Retain each
/// record's identifier and observed figures; never invent a subdivision link.
fn apply_publication_view(
    countries: &mut BTreeMap<String, Country>,
    regions: &mut BTreeMap<i64, Region>,
    cities: &mut BTreeMap<i64, City>,
) -> Result<()> {
    if countries.contains_key(GROUPED_SOURCE) && !countries.contains_key(GROUPED_DESTINATION) {
        return Err(invalid("Publication target MA is missing from country data").into());
    }
    for row in regions
        .values_mut()
        .filter(|row| row.country_code == GROUPED_SOURCE)
    {
        row.source_country_code = Some(std::mem::replace(
            &mut row.country_code,
            GROUPED_DESTINATION.into(),
        ));
    }
    for row in cities
        .values_mut()
        .filter(|row| row.country_code == GROUPED_SOURCE)
    {
        row.source_country_code = Some(std::mem::replace(
            &mut row.country_code,
            GROUPED_DESTINATION.into(),
        ));
        if let Some((_, region)) = REVIEWED_REGIONS.iter().find(|(city, _)| *city == row.id) {
            if regions
                .get(region)
                .is_none_or(|region| region.country_code != GROUPED_DESTINATION)
            {
                return Err(invalid(format!(
                    "Reviewed region {region} is missing or has an unexpected parent for city {}",
                    row.id
                ))
                .into());
            }
            row.region_id = Some(*region);
        }
    }
    countries.remove(GROUPED_SOURCE);
    for row in regions.values() {
        if !countries.contains_key(&row.country_code) {
            return Err(invalid(format!("Published region {} has no country", row.id)).into());
        }
    }
    for row in cities.values() {
        if !countries.contains_key(&row.country_code)
            || row.region_id.is_some_and(|region| {
                regions
                    .get(&region)
                    .is_none_or(|region| region.country_code != row.country_code)
            })
        {
            return Err(invalid(format!("Published city {} has an invalid parent", row.id)).into());
        }
    }
    Ok(())
}

/// Keep translations, scripts, and spoken/signed classification independent.
/// A CLDR writing system is evidence of an orthography, not a proficiency claim.
/// ISO codes join the sources; an absent classification becomes JSON null.
fn languages(source: &Path, locales: &[String]) -> Result<Vec<Language>> {
    let mut codes = BTreeMap::new();
    archive(
        source,
        "alternateNamesV2.zip",
        "iso-languagecodes.txt",
        |r| {
            if r.len() >= 4 && language_code(r[0], 3) {
                let public_code = if language_code(r[2], 2) { r[2] } else { r[0] };
                codes
                    .entry(r[0].to_owned())
                    .or_insert((public_code.to_owned(), r[3].to_owned()));
            }
            Ok(())
        },
    )?;
    let mut glottocodes = BTreeMap::new();
    let mut languages = csv::Reader::from_path(source.join("glottolog-languages.csv"))?;
    let header = languages.headers()?.clone();
    let (lang_id, iso, level) = (
        header_at(&header, "ID")?,
        header_at(&header, "ISO639P3code")?,
        header_at(&header, "Level")?,
    );
    for row in languages.records() {
        let row = row?;
        if row.get(level) == Some("language") && row.get(iso).is_some_and(|v| !v.is_empty()) {
            glottocodes.insert(row[lang_id].to_owned(), row[iso].to_owned());
        }
    }
    let mut usage = BTreeMap::<String, (bool, bool)>::new();
    let mut values = csv::Reader::from_path(source.join("glottolog-values.csv"))?;
    let header = values.headers()?.clone();
    let (id, param, value) = (
        header_at(&header, "Language_ID")?,
        header_at(&header, "Parameter_ID")?,
        header_at(&header, "Value")?,
    );
    for row in values.records() {
        let row = row?;
        if row.get(param) != Some("category") {
            continue;
        }
        if let Some(iso) = glottocodes.get(&row[id]) {
            let flags = usage.entry(iso.clone()).or_default();
            flags.0 |= &row[value] == "Spoken_L1_Language";
            flags.1 |= &row[value] == "Sign_Language";
        }
    }
    let xml = fs::read_to_string(source.join("cldr-supplementalData.xml"))?;
    let mut reader = Reader::from_str(&xml);
    let mut scripts = BTreeMap::<String, BTreeSet<String>>::new();
    loop {
        match reader.read_event()? {
            Event::Start(e) | Event::Empty(e) if e.name().as_ref() == "language" => {
                if let (Some(code), Some(list)) = (attr(&e, "type")?, attr(&e, "scripts")?) {
                    scripts.entry(code).or_default().extend(
                        list.split_whitespace()
                            .filter(|s| !matches!(*s, "Zxxx" | "Zyyy" | "Zzzz"))
                            .map(str::to_owned),
                    );
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut translations = BTreeMap::new();
    for locale in locales {
        translations.insert(locale, cldr_names(source, locale)?);
    }
    let mut output = BTreeMap::new();
    for (iso, (code, fallback)) in codes {
        let (spoken, signed) = usage.get(&iso).copied().unwrap_or_default();
        let scripts: BTreeSet<String> = scripts
            .get(&code)
            .into_iter()
            .flatten()
            .chain(scripts.get(&iso).into_iter().flatten())
            .cloned()
            .collect();
        let mut label = Label::new();
        for (locale, translations) in &translations {
            if let Some(name) = translations.get(&code).or_else(|| translations.get(&iso)) {
                label.insert((*locale).clone(), name.clone());
            }
        }
        label.entry("en".into()).or_insert(fallback);
        put(
            &mut output,
            code.clone(),
            Language {
                code,
                iso639_3: iso,
                label,
                spoken: if spoken {
                    Some(true)
                } else if signed {
                    Some(false)
                } else {
                    None
                },
                written: (!scripts.is_empty()).then_some(true),
                signed: signed.then_some(true),
                scripts,
            },
        )?;
    }
    Ok(output.into_values().collect())
}

fn cldr_names(source: &Path, locale: &str) -> Result<Label> {
    let xml = fs::read_to_string(source.join(format!("cldr-{locale}.xml")))?;
    let mut reader = Reader::from_str(&xml);
    let mut entries = Label::new();
    let mut in_languages = false;
    loop {
        match reader.read_event()? {
            Event::Start(e) if e.name().as_ref() == "languages" => in_languages = true,
            Event::End(e) if e.name().as_ref() == "languages" => in_languages = false,
            Event::Start(e) if in_languages && e.name().as_ref() == "language" => {
                let code = attr(&e, "type")?;
                let alternate = attr(&e, "alt")?.is_some();
                let name = quick_xml::escape::unescape(&reader.read_text(e.name())?)?.into_owned();
                if !alternate
                    && name != "↑↑↑"
                    && let Some(code) = code
                {
                    entries.insert(code, name);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(entries)
}

pub(crate) fn attr(e: &BytesStart<'_>, key: &str) -> Result<Option<String>> {
    for a in e.attributes() {
        let a = a?;
        if a.key.as_ref() == key {
            let value = a.value.as_ref();
            return Ok(Some(quick_xml::escape::unescape(value)?.into_owned()));
        }
    }
    Ok(None)
}

fn header_at(header: &csv::StringRecord, name: &str) -> Result<usize> {
    header
        .iter()
        .position(|field| field == name)
        .ok_or_else(|| invalid(format!("Missing CSV header {name}")).into())
}
fn language_code(code: &str, n: usize) -> bool {
    code.len() == n && code.bytes().all(|b| b.is_ascii_lowercase())
}
fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}
fn field<'a>(r: &'a [&str], field: usize) -> Result<&'a str> {
    r.get(field)
        .copied()
        .ok_or_else(|| invalid(format!("Missing TSV field {field}")).into())
}
fn put<K: Ord + std::fmt::Debug, V>(map: &mut BTreeMap<K, V>, key: K, value: V) -> Result<()> {
    if map.contains_key(&key) {
        return Err(invalid(format!("Duplicate reference {key:?}")).into());
    }
    map.insert(key, value);
    Ok(())
}
fn names(names: [&str; 4]) -> Label {
    ["en", "fr", "ar", "he"]
        .into_iter()
        .zip(names)
        .map(|(k, v)| (k.into(), v.into()))
        .collect()
}
fn one_name(code: &str, text: &str) -> Label {
    BTreeMap::from([(code.into(), text.into())])
}

fn archive<F>(source: &Path, file: &str, item: &str, f: F) -> Result<()>
where
    F: FnMut(&[&str]) -> Result<()>,
{
    let mut zip = ZipArchive::new(File::open(source.join(file))?)?;
    rows(BufReader::new(zip.by_name(item)?), f)
}
/// Stream large TSV inputs. Allocate only a single line while processing the
/// multilingual GeoNames archive instead of extracting it to disk.
fn rows<R: BufRead, F: FnMut(&[&str]) -> Result<()>>(mut input: R, mut f: F) -> Result<()> {
    let mut line = String::new();
    loop {
        line.clear();
        if input.read_line(&mut line)? == 0 {
            break;
        }
        let text = line.trim_end_matches(['\n', '\r']);
        if !text.is_empty() && !text.starts_with('#') {
            let fields: Vec<_> = text.split('\t').collect();
            f(&fields)?;
        }
    }
    Ok(())
}
