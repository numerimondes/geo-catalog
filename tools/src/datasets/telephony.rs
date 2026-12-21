//! E.164 calling codes from a pinned Google libphonenumber region snapshot.

use crate::datasets::geography::Result;
use quick_xml::{Reader, events::Event};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, BufReader},
    path::{Path, PathBuf},
};

pub const VERSION: &str = "v9.0.45";
pub const SOURCE: &str =
    "https://github.com/google/libphonenumber/blob/v9.0.45/resources/PhoneNumberMetadata.xml";

pub fn snapshot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../data/telephony")
        .join(format!("libphonenumber-{VERSION}"))
        .join("PhoneNumberMetadata.xml")
}

/// An E.164 country calling code consists of one to three digits and never
/// starts with zero. A leading plus is for display, not part of the code.
pub fn is_calling_code(value: &str) -> bool {
    (1..=3).contains(&value.len())
        && !value.starts_with('0')
        && value.bytes().all(|byte| byte.is_ascii_digit())
}

/// The upstream countryCode is already the country calling code: never append
/// leadingDigits, national prefixes or trunk codes when regions share a plan.
pub fn read_calling_codes(path: &Path) -> Result<BTreeMap<String, String>> {
    let mut reader = Reader::from_reader(BufReader::new(File::open(path)?));
    let mut codes = BTreeMap::new();
    let mut buffer = Vec::new();
    loop {
        match reader.read_event_into(&mut buffer)? {
            Event::Start(element) | Event::Empty(element)
                if element.name().as_ref() == "territory" =>
            {
                let (mut region, mut code) = (None, None);
                for attribute in element.attributes() {
                    let attribute = attribute?;
                    match attribute.key.as_ref() {
                        "id" => {
                            region = Some(
                                quick_xml::escape::unescape(attribute.value.as_ref())?.into_owned(),
                            )
                        }
                        "countryCode" => {
                            code = Some(
                                quick_xml::escape::unescape(attribute.value.as_ref())?.into_owned(),
                            )
                        }
                        _ => {}
                    }
                }
                let region = region
                    .ok_or_else(|| io::Error::other("Phone metadata territory has no region ID"))?;
                if region == "001" {
                    continue; // Global service codes are not geo-catalog territories.
                }
                let code = code.ok_or_else(|| {
                    io::Error::other(format!("Missing calling code for {region}"))
                })?;
                if region.len() != 2
                    || !region.bytes().all(|byte| byte.is_ascii_uppercase())
                    || !is_calling_code(&code)
                {
                    return Err(io::Error::other(format!(
                        "Invalid phone metadata region or calling code: {region} {code}"
                    ))
                    .into());
                }
                if codes.insert(region.clone(), code).is_some() {
                    return Err(io::Error::other(format!(
                        "Duplicate phone metadata territory: {region}"
                    ))
                    .into());
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }
    if codes.is_empty() {
        return Err(
            io::Error::other("No geographical calling-code records in phone metadata").into(),
        );
    }
    Ok(codes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_metadata_keeps_only_country_calling_codes() {
        let codes = read_calling_codes(&snapshot()).unwrap();
        for (region, code) in [("MA", "212"), ("US", "1"), ("AG", "1"), ("VA", "39")] {
            assert_eq!(codes[region], code);
        }
        assert!(!codes.contains_key("AQ"));
        assert!(!codes.contains_key("001"));
    }
}
