//! Reusable cardinal/ordinal CLDR rule sets and separate nominal grammatical features.
//! Conditions are source strings, not executable code; order and samples are preserved.
use super::geography::{Language, Result, attr};
use quick_xml::{Reader, events::Event};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
};

pub const FILES: [&str; 3] = [
    "cldr-plurals.xml",
    "cldr-ordinals.xml",
    "cldr-grammaticalFeatures.xml",
];

#[derive(Clone, Serialize)]
pub struct Rule {
    category: String,
    condition: String,
    samples: String,
}
#[derive(Serialize)]
pub struct PluralSchema {
    id: String,
    kind: String,
    rules: Vec<Rule>,
}
#[derive(Serialize)]
pub struct LocalePluralSchema {
    id: String,
    source_locale: String,
    language_code: Option<String>,
    kind: String,
    schema_id: String,
}
#[derive(Clone, Serialize)]
pub struct Feature {
    feature: String,
    scope: Option<String>,
    values: Vec<String>,
}
#[derive(Serialize)]
pub struct LocaleGrammar {
    id: String,
    source_locale: String,
    language_code: Option<String>,
    targets: String,
    features: Vec<Feature>,
}
pub struct Dataset {
    pub schemas: Vec<PluralSchema>,
    pub links: Vec<LocalePluralSchema>,
    pub grammar: Vec<LocaleGrammar>,
}
fn invalid(message: &str) -> io::Error {
    io::Error::other(message)
}
pub fn read(source: &Path, languages: &[Language]) -> Result<Dataset> {
    let mut codes = BTreeMap::new();
    for lang in languages {
        codes.insert(lang.code.as_str(), lang.code.as_str());
        codes.insert(lang.iso639_3.as_str(), lang.code.as_str());
    }
    let language_key = |locale: &str| {
        codes
            .get(locale.split(['_', '-']).next().unwrap_or(locale))
            .map(|value| (*value).to_owned())
    };
    let mut schemas = BTreeMap::new();
    let mut links = BTreeMap::new();
    for (file, kind) in [(FILES[0], "cardinal"), (FILES[1], "ordinal")] {
        let xml = fs::read_to_string(source.join(file))?;
        let mut reader = Reader::from_str(&xml);
        let mut locales = String::new();
        let mut rules = Vec::<Rule>::new();
        let mut category = None;
        let mut text = String::new();
        loop {
            match reader.read_event()? {
                Event::Start(e) if e.name().as_ref() == "plurals" => {
                    if attr(&e, "type")?.as_deref() != Some(kind) {
                        return Err(invalid("Wrong CLDR plural type").into());
                    }
                }
                Event::Start(e) if e.name().as_ref() == "pluralRules" => {
                    locales =
                        attr(&e, "locales")?.ok_or_else(|| invalid("Missing plural locales"))?;
                    rules.clear();
                }
                Event::Start(e) if e.name().as_ref() == "pluralRule" => {
                    category = attr(&e, "count")?;
                    text.clear();
                }
                Event::Text(e) if category.is_some() => text.push_str(e.as_ref()),
                Event::End(e) if e.name().as_ref() == "pluralRule" => {
                    let category = category
                        .take()
                        .ok_or_else(|| invalid("Missing plural category"))?;
                    if !matches!(
                        category.as_str(),
                        "zero" | "one" | "two" | "few" | "many" | "other"
                    ) || rules.iter().any(|r| r.category == category)
                    {
                        return Err(invalid("Invalid or duplicate plural category").into());
                    }
                    let (condition, samples) = text
                        .split_once('@')
                        .map_or((text.as_str(), ""), |(a, b)| (a, b));
                    rules.push(Rule {
                        category,
                        condition: condition.trim().to_owned(),
                        samples: if samples.is_empty() {
                            String::new()
                        } else {
                            format!("@{}", samples.trim())
                        },
                    });
                }
                Event::End(e) if e.name().as_ref() == "pluralRules" => {
                    if !rules.iter().any(|r| r.category == "other") {
                        return Err(invalid("Missing other plural category").into());
                    }
                    let canonical: Vec<_> =
                        rules.iter().map(|r| (&r.category, &r.condition)).collect();
                    let hash = Sha256::digest(serde_json::to_vec(&canonical)?);
                    let id = format!("{kind}:{hash:x}");
                    schemas.entry(id.clone()).or_insert_with(|| PluralSchema {
                        id: id.clone(),
                        kind: kind.to_owned(),
                        rules: rules.clone(),
                    });
                    for locale in locales.split_whitespace() {
                        let key = format!("{kind}:{locale}");
                        if links
                            .insert(
                                key.clone(),
                                LocalePluralSchema {
                                    id: key,
                                    source_locale: locale.to_owned(),
                                    language_code: language_key(locale),
                                    kind: kind.to_owned(),
                                    schema_id: id.clone(),
                                },
                            )
                            .is_some()
                        {
                            return Err(invalid("Duplicate locale-plural schema link").into());
                        }
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
    }
    let xml = fs::read_to_string(source.join(FILES[2]))?;
    let mut reader = Reader::from_str(&xml);
    let mut grammar = BTreeMap::new();
    let mut group: Option<(String, String, Vec<Feature>)> = None;
    loop {
        match reader.read_event()? {
            Event::Start(e) if e.name().as_ref() == "grammaticalFeatures" => {
                group = Some((
                    attr(&e, "locales")?.ok_or_else(|| invalid("Missing grammar locales"))?,
                    attr(&e, "targets")?.ok_or_else(|| invalid("Missing grammar targets"))?,
                    Vec::new(),
                ));
            }
            Event::Empty(e) if e.name().as_ref() == "grammaticalFeatures" => {
                let locales =
                    attr(&e, "locales")?.ok_or_else(|| invalid("Missing grammar locales"))?;
                let targets =
                    attr(&e, "targets")?.ok_or_else(|| invalid("Missing grammar targets"))?;
                for locale in locales.split_whitespace() {
                    let id = format!("{locale}:{targets}");
                    grammar.insert(
                        id.clone(),
                        LocaleGrammar {
                            id,
                            source_locale: locale.to_owned(),
                            language_code: language_key(locale),
                            targets: targets.clone(),
                            features: Vec::new(),
                        },
                    );
                }
            }
            Event::Start(e) | Event::Empty(e)
                if group.is_some() && e.name().as_ref().starts_with("grammatical") =>
            {
                let (_, _, features) = group.as_mut().unwrap();
                features.push(Feature {
                    feature: e.name().as_ref().to_owned(),
                    scope: attr(&e, "scope")?,
                    values: attr(&e, "values")?
                        .unwrap_or_default()
                        .split_whitespace()
                        .map(str::to_owned)
                        .collect(),
                });
            }
            Event::End(e) if e.name().as_ref() == "grammaticalFeatures" => {
                let (locales, targets, features) = group
                    .take()
                    .ok_or_else(|| invalid("Missing grammar group"))?;
                for locale in locales.split_whitespace() {
                    let id = format!("{locale}:{targets}");
                    if grammar
                        .insert(
                            id.clone(),
                            LocaleGrammar {
                                id,
                                source_locale: locale.to_owned(),
                                language_code: language_key(locale),
                                targets: targets.clone(),
                                features: features.clone(),
                            },
                        )
                        .is_some()
                    {
                        return Err(invalid("Duplicate grammatical feature group").into());
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let kinds: BTreeSet<_> = schemas.values().map(|s| s.kind.as_str()).collect();
    if kinds.len() != 2 || links.is_empty() || grammar.is_empty() {
        return Err(invalid("Incomplete CLDR grammar data").into());
    }
    Ok(Dataset {
        schemas: schemas.into_values().collect(),
        links: links.into_values().collect(),
        grammar: grammar.into_values().collect(),
    })
}
