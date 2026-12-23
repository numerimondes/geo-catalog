//! Validate the exact staged formats, not just the input digests.
//! SQL is executed only after comparison to a deterministic SQL rendering of
//! the verified JSON, so custom statements cannot enter the audit databases.

use crate::cli::display::console_println as println;
use crate::{
    datasets::geography::Result,
    pipeline::{export, sql_engines},
};
use rusqlite::Connection;
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, BufReader},
    path::Path,
};

pub(crate) const SCHEMA: &[(&str, &str, &str)] = &[
    ("worlds", "id", "id,label"),
    ("continents", "code", "code,world_id,label"),
    (
        "countries",
        "code",
        "code,code3,geoname_id,continent_code,calling_code,label",
    ),
    (
        "regions",
        "id",
        "id,code,country_code,source_country_code,label",
    ),
    (
        "cities",
        "id",
        "id,country_code,source_country_code,region_id,latitude,longitude,population,label",
    ),
    (
        "languages",
        "code",
        "code,iso639_3,label,scripts,spoken,written,signed",
    ),
    ("label_locales", "code", "code,language_code"),
    ("currencies", "code", "code,label,symbol,minor_unit_digits"),
    (
        "territory_currencies",
        "id",
        "id,source_territory_code,country_code,currency_code,valid_from,valid_through,start_timezone,end_timezone,tender",
    ),
    (
        "domain_extensions",
        "name",
        "name,unicode_label,kind,country_code",
    ),
    ("domain_registrars", "iana_id", "iana_id,name,source_status"),
    (
        "domain_provider_directories",
        "extension",
        "extension,source_url,source_label,checked_on",
    ),
    (
        "territory_languages",
        "id",
        "id,source,source_territory_code,country_code,source_language_tag,language_code,source_glottocode,source_language_name,source_level,source_category,official_status,population_percent,literacy_percent,writing_percent,source_references",
    ),
    ("plural_schemas", "id", "id,kind,rules"),
    (
        "language_plural_schemas",
        "id",
        "id,source_locale,language_code,kind,schema_id",
    ),
    (
        "language_grammar_features",
        "id",
        "id,source_locale,language_code,targets,features",
    ),
    (
        "language_statuses",
        "id",
        "id,source,source_language_code,language_code,language_type,scope,vitality,classification",
    ),
    (
        "geographic_boundaries",
        "id",
        "id,kind,classification,source_feature_id,source_country_code,country_code,source_version,scale_denominator,source,geometry",
    ),
    (
        "marine_areas",
        "id",
        "id,kind,name,source_feature_id,source_version,scale_denominator,source,geometry",
    ),
    ("islands","id","id,kind,name,source_feature_id,source_version,scale_denominator,source,geometry"),
];

/// One version-aware schema governs completeness of both JSON and the bundle.
fn schema_for_version(tag: &str) -> &'static [(&'static str, &'static str, &'static str)] {
    let count = if crate::datasets::domains::required(tag) {
        SCHEMA.len()
            - 5 * usize::from(!crate::datasets::territory_languages::required(tag))
            - 3 * usize::from(!crate::datasets::cartography::required(tag))
    } else if !tag.starts_with("v0.0.") && !tag.starts_with("v0.1.") {
        9
    } else {
        7
    };
    &SCHEMA[..count]
}

fn expected_assets(tag: &str) -> BTreeSet<String> {
    let mut files: BTreeSet<_> = schema_for_version(tag)
        .iter()
        .map(|(name, _, _)| format!("{name}.json"))
        .collect();
    files.extend(export::sql_asset_names(tag));
    // Metadata and non-table reference artifacts are part of the release contract.
    files.extend(["VERSION", "manifest.json", "census-countries.json"].map(str::to_owned));
    if !tag.starts_with("v0.0.") && !tag.starts_with("v0.1.") {
        files.insert("LICENSE-UNICODE.txt".to_owned());
    }
    if crate::datasets::territory_languages::required(tag) {
        files.extend(["providers.json", "providers.schema.json", "SHA256SUMS"].map(str::to_owned));
    }
    if crate::datasets::cartography::required(tag) {
        files.insert("quality.json".to_owned());
    }
    files
}

/// The manifest alone cannot prove completeness: a broken exporter could omit
/// an entire dataset. Derive required datasets from the output schema, verify
/// the hashes and reject unlisted files or symlinks before publication.
pub(crate) fn verify_release_assets(path: &Path, tag: &str) -> Result<()> {
    let files = export::release_files(path, tag, true)?;
    let mut expected = expected_assets(tag);
    for file in &files {
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| invalid("Invalid release filename"))?;
        if !expected.remove(name) || !fs::symlink_metadata(file)?.file_type().is_file() {
            return Err(invalid(format!("Unexpected release asset: {name}")).into());
        }
    }
    if !expected.is_empty() {
        return Err(invalid(format!("Missing release assets: {expected:?}")).into());
    }
    let actual = fs::read_dir(path)?.collect::<io::Result<Vec<_>>>()?;
    if actual.len() != files.len() {
        return Err(invalid("Release directory contains unlisted artifacts").into());
    }
    Ok(())
}

fn read(path: &Path) -> Result<Value> {
    Ok(serde_json::from_reader(BufReader::new(File::open(path)?))?)
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

pub(crate) fn verify(path: &Path, run: &Path, tag: &str) -> Result<()> {
    let manifest = read(&path.join("manifest.json"))?;
    let entries = manifest["datasets"]
        .as_array()
        .ok_or_else(|| invalid("Datasets missing from manifest"))?;
    let mut expected = Vec::with_capacity(entries.len());
    let mut seen = BTreeSet::new();
    let mut tables = Vec::with_capacity(entries.len());
    // The manifest is not the schema. Only datasets with an explicit output contract are used.
    for (i, entry) in entries.iter().enumerate() {
        let name = entry["key"]
            .as_str()
            .ok_or_else(|| invalid("Invalid dataset name"))?;
        let &(name, key, fields) = SCHEMA
            .iter()
            .find(|(declared, _, _)| *declared == name)
            .ok_or_else(|| invalid(format!("Unknown dataset {name}")))?;
        if !seen.insert(name) || entry["file"]["path"] != format!("{name}.json") {
            return Err(invalid(format!("Duplicate or misnamed dataset {name}")).into());
        }
        println!("      [dataset {}/{}] Check {name}", i + 1, entries.len());
        let rows = read(&path.join(format!("{name}.json")))?;
        let array = rows
            .as_array()
            .ok_or_else(|| invalid(format!("Invalid JSON dataset {name}")))?;
        if array.is_empty() || entry["rows"].as_u64() != Some(array.len() as u64) {
            return Err(invalid(format!("Row count mismatch in {name}.json")).into());
        }
        let columns: BTreeSet<_> = fields.split(',').collect();
        let mut keys = BTreeSet::new();
        for row in array {
            let object = row
                .as_object()
                .ok_or_else(|| invalid(format!("Expected an object in {name}")))?;
            let id = &row[key];
            if !(id.as_str().is_some_and(|s| !s.trim().is_empty())
                || id.as_u64().is_some_and(|n| n > 0))
                || !keys.insert(id.to_string())
                || object.keys().any(|field| !columns.contains(field.as_str()))
            {
                return Err(invalid(format!(
                    "Invalid key, duplicate or undeclared field in {name}: {id}"
                ))
                .into());
            }
            match name {
                "territory_currencies" => currency_period(row)?,
                "islands" => {if !crate::datasets::cartography::valid_island_row(row){return Err(invalid(format!("Invalid island: {id}")).into());}}
                "geographic_boundaries" | "marine_areas" => {
                    if !crate::datasets::cartography::valid_row(row, name == "marine_areas") {
                        return Err(invalid(format!("Invalid cartographic record: {id}")).into());
                    }
                }
                "plural_schemas" => {
                    if !matches!(row["kind"].as_str(), Some("cardinal" | "ordinal"))
                        || !row["rules"]
                            .as_array()
                            .is_some_and(|rules| rules.iter().any(|r| r["category"] == "other"))
                    {
                        return Err(invalid("Invalid plural schema").into());
                    }
                }
                "language_plural_schemas" => {
                    if !matches!(row["kind"].as_str(), Some("cardinal" | "ordinal"))
                        || row["source_locale"].as_str().is_none_or(str::is_empty)
                    {
                        return Err(invalid("Invalid locale plural link").into());
                    }
                }
                "language_grammar_features" => {
                    if !row["features"].is_array() {
                        return Err(invalid("Invalid grammar features").into());
                    }
                }
                "territory_languages" => {
                    if !matches!(row["source"].as_str(), Some("cldr" | "glottolog"))
                        || row["source_language_tag"]
                            .as_str()
                            .is_none_or(str::is_empty)
                        || row["source_territory_code"]
                            .as_str()
                            .is_none_or(str::is_empty)
                    {
                        return Err(invalid(format!("Invalid territory language: {id}")).into());
                    }
                    for field in ["population_percent", "literacy_percent", "writing_percent"] {
                        if !row[field].is_null()
                            && !row[field]
                                .as_f64()
                                .is_some_and(|v| (0.0..=100.0).contains(&v))
                        {
                            return Err(
                                invalid(format!("Invalid language percentage: {id}")).into()
                            );
                        }
                    }
                    if row["source"] == "glottolog"
                        && [
                            "official_status",
                            "population_percent",
                            "literacy_percent",
                            "writing_percent",
                        ]
                        .iter()
                        .any(|field| !row[*field].is_null())
                    {
                        return Err(
                            invalid(format!("Invented Glottolog estimate/status: {id}")).into()
                        );
                    }
                }
                "domain_extensions" => match row["kind"].as_str() {
                    Some("country-code") => {}
                    Some("generic" | "special-use" | "test") if row["country_code"].is_null() => {}
                    _ => {
                        return Err(invalid(format!(
                            "Invalid extension kind or country link: {id}"
                        ))
                        .into());
                    }
                },
                "domain_registrars" => {
                    if !matches!(
                        row["source_status"].as_str(),
                        Some("Accredited" | "Terminated")
                    ) {
                        return Err(invalid(format!("Invalid registrar status: {id}")).into());
                    }
                }
                "domain_provider_directories" => {
                    let url = row["source_url"].as_str().unwrap_or_default();
                    if !url.strip_prefix("https://").is_some_and(|location| {
                        !location.is_empty()
                            && !location.split('/').next().unwrap_or_default().contains('@')
                    }) || url
                        .chars()
                        .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
                        || !row["checked_on"].as_str().is_some_and(valid_date)
                    {
                        return Err(invalid(format!(
                            "Invalid provider directory URL or date: {id}"
                        ))
                        .into());
                    }
                }
                _ => {}
            }
        }
        expected.push((name, array.len() as u64));
        tables.push(export::Table {
            name,
            title: [""; 5],
            fields,
            rows,
        });
    }
    let required = schema_for_version(tag);
    if seen.len() != required.len() || required.iter().any(|(name, _, _)| !seen.contains(name)) {
        return Err(invalid("The output datasets do not match the version schema").into());
    }
    let census = read(&path.join("census-countries.json"))?;
    let country_keys: BTreeSet<_> = tables
        .iter()
        .find(|table| table.name == "countries")
        .ok_or_else(|| invalid("Countries missing"))?
        .rows
        .as_array()
        .ok_or_else(|| invalid("Countries array missing"))?
        .iter()
        .filter_map(|row| row["code"].as_str())
        .collect();
    let census_countries = census["countries"]
        .as_array()
        .ok_or_else(|| invalid("Invalid census country index"))?;
    let mut census_keys = BTreeSet::new();
    for row in census_countries {
        let code = row["country_code"]
            .as_str()
            .ok_or_else(|| invalid("A census row has no country"))?;
        if !country_keys.contains(code) || !census_keys.insert(code) {
            return Err(invalid(format!("Census country unknown or duplicated: {code}")).into());
        }
    }
    assert_label_links(&tables)?;
    println!(
        "      JSON: {} datasets checked; keys, locale links and census index verified.",
        tables.len()
    );

    let sql_dir = run.join("verified-sql");
    fs::create_dir(&sql_dir)?;
    export::verify_sql_for_rows(&tables, path, &sql_dir)?;
    drop(tables);
    println!("      SQL: all three files match the staged JSON.");

    println!("      [SQL import 1/3] SQLite");
    let db = Connection::open_in_memory()?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")?;
    db.execute_batch(&fs::read_to_string(sql_dir.join("sqlite.sql"))?)?;
    let broken = db.prepare("PRAGMA foreign_key_check")?.exists([])?;
    if broken {
        return Err(invalid("SQLite reports broken foreign keys").into());
    }
    for (name, count) in &expected {
        let actual: i64 = db.query_row(&format!("SELECT count(*) FROM {name}"), [], |row| {
            row.get(0)
        })?;
        if u64::try_from(actual).ok() != Some(*count) {
            return Err(invalid(format!("SQLite row count mismatch: {name}")).into());
        }
    }
    println!("      [1/3 OK] SQLite: full import, row counts and foreign keys passed.");
    sql_engines::verify(&sql_dir, tag, &expected)?;
    fs::remove_dir_all(sql_dir)?;
    Ok(())
}

fn assert_label_links(tables: &[export::Table]) -> Result<()> {
    let lookup = |name| {
        tables
            .iter()
            .find(|table| table.name == name)
            .and_then(|table| table.rows.as_array())
    };
    let locales: BTreeSet<_> = lookup("label_locales")
        .ok_or_else(|| invalid("Missing label locales"))?
        .iter()
        .filter_map(|row| row["code"].as_str())
        .collect();
    for table in tables {
        let rows = table
            .rows
            .as_array()
            .ok_or_else(|| invalid("Missing dataset rows"))?;
        for row in rows {
            for field in ["label", "symbol"] {
                if let Some(labels) = row[field].as_object() {
                    if labels.iter().any(|(locale, text)| {
                        !locales.contains(locale.as_str())
                            || text.as_str().is_none_or(|label| label.trim().is_empty())
                    }) {
                        return Err(invalid(format!(
                            "Invalid localized {field} in {}",
                            table.name
                        ))
                        .into());
                    }
                }
            }
        }
    }
    Ok(())
}

fn currency_period(row: &Value) -> Result<()> {
    let from = row["valid_from"].as_str();
    let through = row["valid_through"].as_str();
    if from.is_some_and(|date| !valid_date(date))
        || through.is_some_and(|date| !valid_date(date))
        || from.zip(through).is_some_and(|(start, end)| start > end)
        || !row["tender"].is_boolean()
    {
        return Err(invalid(format!("Invalid currency usage period: {}", row["id"])).into());
    }
    Ok(())
}

fn valid_date(value: &str) -> bool {
    if crate::validate_snapshot(value).is_err() {
        return false;
    }
    let Ok(year) = value[..4].parse::<u16>() else {
        return false;
    };
    let Ok(month) = value[5..7].parse::<usize>() else {
        return false;
    };
    let Ok(day) = value[8..].parse::<u8>() else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    year > 0
        && day > 0
        && month
            .checked_sub(1)
            .and_then(|i| days.get(i))
            .is_some_and(|n| day <= *n)
}

#[cfg(test)]
mod tests {
    use super::{expected_assets, verify};
    #[test]
    fn assets_follow_the_versioned_schema() {
        let recent = expected_assets("v0.2.2");
        assert!(recent.contains("language_statuses.json"));
        assert!(recent.contains("postgresql.sql.gz"));
        assert!(!recent.contains("postgresql.sql"));
        assert_eq!(recent.len(), 27);
        let legacy = expected_assets("v0.2.1");
        assert!(legacy.contains("postgresql.sql"));
        assert!(!legacy.contains("language_statuses.json"));
    }
    use crate::cli::workspace;
    use std::{env, fs, path::PathBuf};

    #[test]
    #[ignore = "requires a real candidate export and local PostgreSQL/MariaDB"]
    fn real_export_passes_all_output_checks() {
        let bundle = PathBuf::from(
            env::var_os("GEO_TEST_OUTPUT_BUNDLE").expect("set GEO_TEST_OUTPUT_BUNDLE"),
        );
        let tag = fs::read_to_string(bundle.join("VERSION")).expect("read the real bundle version");
        let run = workspace::allocate("output-test").expect("test scratch directory");
        verify(&bundle, &run, tag.trim()).expect("the real release artifacts should import");
        fs::remove_dir_all(run).expect("remove test output");
    }
}
