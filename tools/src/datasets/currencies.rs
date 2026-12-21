//! Read CLDR currency identities and territory usage independently of borders.
//!
//! Periods can overlap (for example, France's changeover to the euro). Preserve
//! the source's calendar dates, time zones and non-tender entries; do not fill
//! unknown dates, derive minor-unit names, or infer usage from a country code.

use crate::datasets::geography::{Country, GROUPED_SOURCE, Label, Result, attr};
use quick_xml::{Reader, events::Event};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
};

#[derive(Default, Serialize)]
pub struct Currency {
    pub code: String,
    pub label: Label,
    pub symbol: Label,
    pub minor_unit_digits: u8,
}

#[derive(Serialize)]
pub struct Usage {
    pub id: String,
    pub source_territory_code: String,
    pub country_code: Option<String>,
    pub currency_code: String,
    pub valid_from: Option<String>,
    pub valid_through: Option<String>,
    pub start_timezone: Option<String>,
    pub end_timezone: Option<String>,
    pub tender: bool,
}

pub struct CurrencyData {
    pub currencies: Vec<Currency>,
    pub usage: Vec<Usage>,
}

/// Read the exact CLDR inputs already fingerprinted by the manifest. Retain
/// historical source areas without falsely assigning their periods to a modern
/// country; the public view's excluded territory is not emitted separately.
pub fn read(source: &Path, locales: &[String], countries: &[Country]) -> Result<CurrencyData> {
    let current: BTreeSet<_> = countries
        .iter()
        .map(|country| country.code.as_str())
        .collect();
    let xml = fs::read_to_string(source.join("cldr-supplementalData.xml"))?;
    let mut reader = Reader::from_str(&xml);
    let mut region = None;
    let mut in_currencies = false;
    let mut fractions = BTreeMap::new();
    let mut currencies = BTreeMap::new();
    let mut usage = BTreeMap::new();
    loop {
        match reader.read_event()? {
            Event::Start(e) if e.name().as_ref() == "currencyData" => in_currencies = true,
            Event::End(e) if e.name().as_ref() == "currencyData" => break,
            Event::Start(e) if in_currencies && e.name().as_ref() == "region" => {
                region = attr(&e, "iso3166")?;
            }
            Event::End(e) if e.name().as_ref() == "region" => region = None,
            Event::Empty(e) if in_currencies && e.name().as_ref() == "info" => {
                if let (Some(code), Some(digits)) = (attr(&e, "iso4217")?, attr(&e, "digits")?) {
                    if fractions.insert(code, digits.parse::<u8>()?).is_some() {
                        return Err(io::Error::other("Duplicate CLDR currency precision").into());
                    }
                }
            }
            Event::Empty(e) if in_currencies && e.name().as_ref() == "currency" => {
                let territory = region
                    .as_deref()
                    .ok_or_else(|| io::Error::other("CLDR currency has no region"))?;
                if territory == GROUPED_SOURCE {
                    continue;
                }
                let code = attr(&e, "iso4217")?
                    .ok_or_else(|| io::Error::other("CLDR currency has no ISO code"))?;
                if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_uppercase()) {
                    return Err(
                        io::Error::other(format!("Invalid CLDR currency code {code}")).into(),
                    );
                }
                let from = attr(&e, "from")?;
                let through = attr(&e, "to")?;
                for date in from.iter().chain(through.iter()) {
                    crate::validate_snapshot(date)?;
                }
                if matches!((&from, &through), (Some(a), Some(b)) if a > b) {
                    return Err(io::Error::other(format!(
                        "Reversed CLDR currency period: {territory}/{code}"
                    ))
                    .into());
                }
                let start_timezone = attr(&e, "tz")?;
                let end_timezone = attr(&e, "to-tz")?;
                if (from.is_none() && start_timezone.is_some())
                    || (through.is_none() && end_timezone.is_some())
                {
                    return Err(io::Error::other("CLDR currency time zone without a date").into());
                }
                let tender = match attr(&e, "tender")?.as_deref() {
                    None | Some("true") => true,
                    Some("false") => false,
                    _ => return Err(io::Error::other("Invalid CLDR tender attribute").into()),
                };
                let id = format!(
                    "{territory}:{code}:{}:{}:{}:{}:{tender}",
                    from.as_deref().unwrap_or(""),
                    through.as_deref().unwrap_or(""),
                    start_timezone.as_deref().unwrap_or(""),
                    end_timezone.as_deref().unwrap_or("")
                );
                let row = Usage {
                    id: id.clone(),
                    source_territory_code: territory.into(),
                    country_code: current.contains(territory).then(|| territory.to_owned()),
                    currency_code: code.clone(),
                    valid_from: from,
                    valid_through: through,
                    start_timezone,
                    end_timezone,
                    tender,
                };
                if usage.insert(id, row).is_some() {
                    return Err(io::Error::other("Duplicate CLDR currency usage period").into());
                }
                currencies.entry(code.clone()).or_insert(Currency {
                    code,
                    ..Currency::default()
                });
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if usage.is_empty() {
        return Err(io::Error::other("No territory currency usage found in CLDR").into());
    }
    let standard = fractions
        .get("DEFAULT")
        .ok_or_else(|| io::Error::other("CLDR default currency precision missing"))?;
    for currency in currencies.values_mut() {
        currency.minor_unit_digits = *fractions.get(&currency.code).unwrap_or(standard);
    }
    for locale in locales {
        read_labels(source, locale, &mut currencies)?;
    }
    Ok(CurrencyData {
        currencies: currencies.into_values().collect(),
        usage: usage.into_values().collect(),
    })
}

/// Only export literal translations from the requested locale file. CLDR's
/// inheritance marker means this file supplies no translation for the field.
fn read_labels(
    source: &Path,
    locale: &str,
    currencies: &mut BTreeMap<String, Currency>,
) -> Result<()> {
    let xml = fs::read_to_string(source.join(format!("cldr-{locale}.xml")))?;
    let mut reader = Reader::from_str(&xml);
    let mut within = false;
    let mut code = None;
    loop {
        match reader.read_event()? {
            Event::Start(e) if e.name().as_ref() == "currencies" => within = true,
            Event::End(e) if e.name().as_ref() == "currencies" => break,
            Event::Start(e) if within && e.name().as_ref() == "currency" => {
                code = attr(&e, "type")?
            }
            Event::End(e) if e.name().as_ref() == "currency" => code = None,
            Event::Start(e) if within && matches!(e.name().as_ref(), "displayName" | "symbol") => {
                let node = e.name();
                let primary = attr(&e, "alt")?.is_none() && attr(&e, "count")?.is_none();
                let raw = reader.read_text(node)?;
                let value = quick_xml::escape::unescape(&raw)?;
                if primary
                    && !value.trim().is_empty()
                    && value != "↑↑↑"
                    && let Some(currency) = code.as_ref().and_then(|key| currencies.get_mut(key))
                {
                    let map = if node.as_ref() == "symbol" {
                        &mut currency.symbol
                    } else {
                        &mut currency.label
                    };
                    map.insert(locale.to_owned(), value.into_owned());
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(())
}
