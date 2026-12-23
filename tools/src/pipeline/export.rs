//! Serialize one validated model into data-only release artifacts.
//!
//! SQL uses explicit dialect adapters. Values are encoded independently of SQL
//! escaping settings, so quotes and non-Latin names cannot alter a statement.
//! A release directory only becomes visible after all its artifacts are written.

use crate::datasets::geography::{CLDR, Catalog, GEONAMES, GLOTTOLOG, Result};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, BufWriter, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub(crate) struct Table {
    pub(crate) name: &'static str,
    pub(crate) title: [&'static str; 5],
    pub(crate) fields: &'static str,
    pub(crate) rows: Value,
}

#[derive(Clone, Copy)]
enum Engine {
    Postgres,
    Sqlite,
    Mysql,
}

impl Engine {
    fn name(self) -> &'static str {
        match self {
            Self::Postgres => "postgresql",
            Self::Sqlite => "sqlite",
            Self::Mysql => "mysql",
        }
    }
    fn literal(self, s: &str, json: bool) -> String {
        let data = hex(s.as_bytes());
        match self {
            Self::Postgres => format!(
                "convert_from(decode('{data}','hex'),'UTF8'){}",
                if json { "::jsonb" } else { "" }
            ),
            Self::Sqlite => format!("CAST(X'{data}' AS TEXT)"),
            Self::Mysql => format!("CONVERT(X'{data}' USING utf8mb4)"),
        }
    }
}

/// Write separate joinable JSON datasets and complete relational SQL exports.
/// The manifest binds exact lengths and digests to a single version tag.
pub fn export(
    catalog: Catalog,
    source: &Path,
    out: &Path,
    locales: &[String],
    snapshot: &str,
    tag: &str,
    census_reference: Option<&Path>,
) -> Result<()> {
    let version = tag.trim_start_matches('v').split('.').collect::<Vec<_>>();
    let historical = matches!(version.as_slice(), [major, minor, _] if *major != "0" || !matches!(*minor, "0" | "1"));
    let money = historical
        .then(|| crate::datasets::currencies::read(source, locales, &catalog.countries))
        .transpose()?;
    let domains_path = source.join(crate::datasets::domains::FILE);
    let domains = if crate::datasets::domains::required(tag) {
        Some(crate::datasets::domains::read(
            &domains_path,
            &catalog.countries,
        )?)
    } else {
        None
    };
    let registrars = crate::datasets::registrars::required(tag)
        .then(|| crate::datasets::registrars::read(&source.join(crate::datasets::registrars::FILE)))
        .transpose()?;
    let provider_directories = domains
        .as_ref()
        .map(|domains| crate::datasets::provider_directories::read(&domains.rows))
        .transpose()?;
    let territory_languages = crate::datasets::territory_languages::required(tag)
        .then(|| {
            crate::datasets::territory_languages::read(
                source,
                &catalog.countries,
                &catalog.languages,
            )
        })
        .transpose()?;
    let plurals = crate::datasets::territory_languages::required(tag)
        .then(|| crate::datasets::plural_schemas::read(source, &catalog.languages))
        .transpose()?;
    let language_statuses = crate::datasets::territory_languages::required(tag)
        .then(|| crate::datasets::language_statuses::read(source, &catalog.languages))
        .transpose()?;
    let cartography = crate::datasets::cartography::required(tag)
        .then(|| crate::datasets::cartography::read(source, &catalog.countries))
        .transpose()?;
    let mut locale_codes = BTreeSet::new();
    let languages: BTreeSet<_> = catalog
        .languages
        .iter()
        .map(|lang| lang.code.as_str())
        .collect();
    for label in catalog
        .worlds
        .iter()
        .map(|x| &x.label)
        .chain(catalog.continents.iter().map(|x| &x.label))
        .chain(catalog.countries.iter().map(|x| &x.label))
        .chain(catalog.regions.iter().map(|x| &x.label))
        .chain(catalog.cities.iter().map(|x| &x.label))
        .chain(catalog.languages.iter().map(|x| &x.label))
        .chain(
            money
                .iter()
                .flat_map(|x| &x.currencies)
                .flat_map(|row| [&row.label, &row.symbol]),
        )
    {
        locale_codes.extend(label.keys().map(String::as_str));
    }
    let label_locales: Vec<_> = locale_codes
        .into_iter()
        .map(|code| json!({"code":code,"language_code":languages.contains(code).then_some(code)}))
        .collect();
    let mut tables = vec![
        Table {
            name: "worlds",
            title: ["Worlds", "Mondes", "العوالم", "Mundos", "עולמות"],
            fields: "id,label",
            rows: json!(catalog.worlds),
        },
        Table {
            name: "continents",
            title: [
                "Continents",
                "Continents",
                "القارات",
                "Continentes",
                "יבשות",
            ],
            fields: "code,world_id,label",
            rows: json!(catalog.continents),
        },
        Table {
            name: "countries",
            title: [
                "Countries and territories",
                "Pays et territoires",
                "البلدان والأقاليم",
                "Países y territorios",
                "מדינות וטריטוריות",
            ],
            fields: "code,code3,geoname_id,continent_code,calling_code,label",
            rows: json!(catalog.countries),
        },
        Table {
            name: "regions",
            title: ["Regions", "Régions", "المناطق", "Regiones", "אזורים"],
            fields: "id,code,country_code,source_country_code,label",
            rows: json!(catalog.regions),
        },
        Table {
            name: "cities",
            title: ["Cities", "Villes", "المدن", "Ciudades", "ערים"],
            fields: "id,country_code,source_country_code,region_id,latitude,longitude,population,label",
            rows: json!(catalog.cities),
        },
        Table {
            name: "languages",
            title: ["Languages", "Langues", "اللغات", "Idiomas", "שפות"],
            fields: "code,iso639_3,label,scripts,spoken,written,signed",
            rows: json!(catalog.languages),
        },
        Table {
            name: "label_locales",
            title: [
                "Label locales",
                "Langues des libellés",
                "لغات التسميات",
                "Idiomas de etiquetas",
                "שפות תוויות",
            ],
            fields: "code,language_code",
            rows: json!(label_locales),
        },
    ];
    if let Some(money) = money {
        tables.extend([
            Table { name: "currencies", title: ["Currencies", "Devises", "العملات", "Monedas", "מטבעות"],
                fields: "code,label,symbol,minor_unit_digits", rows: json!(money.currencies) },
            Table { name: "territory_currencies", title: ["Historical currency usage", "Historique des devises", "تاريخ العملات", "Historial de monedas", "היסטוריית מטבעות"],
                fields: "id,source_territory_code,country_code,currency_code,valid_from,valid_through,start_timezone,end_timezone,tender", rows: json!(money.usage) },
        ]);
    }
    if let Some(domains) = &domains {
        tables.push(Table {
            name: "domain_extensions",
            title: [
                "Domain extensions",
                "Extensions de domaine",
                "امتدادات النطاقات",
                "Extensiones de dominio",
                "סיומות מתחם",
            ],
            fields: "name,unicode_label,kind,country_code",
            rows: json!(domains.rows),
        });
    }
    if let Some(registrars) = &registrars {
        tables.push(Table {
            name: "domain_registrars",
            title: [
                "Domain registrars",
                "Bureaux d’enregistrement",
                "مسجلو النطاقات",
                "Registradores de dominios",
                "רשמי מתחם",
            ],
            fields: "iana_id,name,source_status",
            rows: json!(registrars),
        });
    }
    if let Some(provider_directories) = &provider_directories {
        tables.push(Table {
            name: "domain_provider_directories",
            title: [
                "Domain provider directories",
                "Annuaires des bureaux d’enregistrement",
                "أدلة مزودي النطاقات",
                "Directorios de proveedores de dominios",
                "מדריכי ספקי מתחמים",
            ],
            fields: "extension,source_url,source_label,checked_on",
            rows: json!(provider_directories),
        });
    }
    let mut coverage = std::collections::BTreeMap::new();
    if let Some(rows) = &territory_languages {
        tables.push(Table {
            name: "territory_languages",
            title: ["Territory languages", "Langues par territoire", "لغات الأقاليم", "Lenguas por territorio", "שפות לפי אזור"],
            fields: "id,source,source_territory_code,country_code,source_language_tag,language_code,source_glottocode,source_language_name,source_level,source_category,official_status,population_percent,literacy_percent,writing_percent,source_references",
            rows: json!(rows),
        });
    }
    if let Some(plurals) = &plurals {
        tables.extend([
            Table {
                name: "plural_schemas",
                title: [
                    "Plural schemas",
                    "Schémas de pluriels",
                    "قواعد الجمع",
                    "Reglas de plural",
                    "כללי ריבוי",
                ],
                fields: "id,kind,rules",
                rows: json!(plurals.schemas),
            },
            Table {
                name: "language_plural_schemas",
                title: [
                    "Language plural schemas",
                    "Schémas de pluriels par langue",
                    "قواعد الجمع حسب اللغة",
                    "Reglas por lengua",
                    "כללים לפי שפה",
                ],
                fields: "id,source_locale,language_code,kind,schema_id",
                rows: json!(plurals.links),
            },
            Table {
                name: "language_grammar_features",
                title: [
                    "Grammar features",
                    "Caractéristiques grammaticales",
                    "خصائص نحوية",
                    "Rasgos gramaticales",
                    "מאפיינים דקדוקיים",
                ],
                fields: "id,source_locale,language_code,targets,features",
                rows: json!(plurals.grammar),
            },
        ]);
    }
    if let Some(rows) = &language_statuses {
        tables.push(Table { name: "language_statuses", title: ["Language status","Statut des langues","حالة اللغات","Estado de lenguas","מעמד שפות"], fields:"id,source,source_language_code,language_code,language_type,scope,vitality,classification", rows:json!(rows) });
    }
    if let Some(cartography) = &cartography {
        tables.push(Table {name:"geographic_boundaries",title:["Geographic boundaries","Limites géographiques","الحدود الجغرافية","Límites geográficos","גבולות גאוגרפיים"],fields:"id,kind,classification,source_feature_id,source_country_code,country_code,source_version,scale_denominator,source,geometry",rows:json!(cartography.boundaries)});
        tables.push(Table {name:"marine_areas",title:["Marine areas","Zones marines","المناطق البحرية","Zonas marinas","אזורים ימיים"],fields:"id,kind,name,source_feature_id,source_version,scale_denominator,source,geometry",rows:json!(cartography.marine)});
        tables.push(Table {name:"islands",title:["Islands","Îles","الجزر","Islas","איים"],fields:"id,kind,name,source_feature_id,source_version,scale_denominator,source,geometry",rows:json!(cartography.islands)});
    }
    let path = out;
    if path.exists() {
        return Err(io::Error::other(format!("{} already exists; export to a new directory, review it, then replace dist/ explicitly", path.display())).into());
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let stage = parent.join(format!(".geo-catalog-{tag}.{}", std::process::id()));
    fs::create_dir(&stage)?;
    let result = (|| -> Result<()> {
        let mut datasets = Vec::new();
        for (i, table) in tables.iter().enumerate() {
            println!("    [dataset {}/{}] {}", i + 1, tables.len(), table.name);
            let filename = stage.join(format!("{}.json", table.name));
            let mut file = BufWriter::new(File::create(&filename)?);
            let records = table
                .rows
                .as_array()
                .ok_or_else(|| io::Error::other("Expected JSON array"))?;
            file.write_all(b"[\n")?;
            coverage.clear();
            for (i, row) in records.iter().enumerate() {
                if i > 0 {
                    file.write_all(b",\n")?;
                }
                serde_json::to_writer(&mut file, row)?;
                if let Some(label) = row["label"].as_object() {
                    for lang in label.keys() {
                        *coverage.entry(lang.clone()).or_insert(0u64) += 1;
                    }
                }
            }
            file.write_all(b"\n]\n")?;
            file.flush()?;
            let label: std::collections::BTreeMap<_, _> = ["en", "fr", "ar", "es", "he"]
                .into_iter()
                .zip(table.title)
                .collect();
            datasets.push(json!({"key":table.name,"label":label,"rows":records.len(),"label_coverage":coverage,"file":metadata(&filename)?}));
        }
        let mut sql = Vec::new();
        let engines = [Engine::Postgres, Engine::Sqlite, Engine::Mysql];
        for (i, engine) in engines.iter().copied().enumerate() {
            println!(
                "    [SQL {}/{}] Generate {}",
                i + 1,
                engines.len(),
                engine.name()
            );
            let filename = stage.join(format!("{}.sql", engine.name()));
            dump(engine, &tables, &filename)?;
            if crate::datasets::territory_languages::required(tag) {
                println!(
                    "    [SQL {}/{}] Compress {}",
                    i + 1,
                    engines.len(),
                    engine.name()
                );
                let compressed = stage.join(format!("{}.sql.gz", engine.name()));
                let status = Command::new("gzip")
                    .args(["-n", "-9", "-c"])
                    .arg(&filename)
                    .stdout(Stdio::from(File::create(&compressed)?))
                    .status()?;
                if !status.success() {
                    return Err(io::Error::other("SQL compression failed").into());
                }
                sql.push(json!({"engine":engine.name(),"compression":"gzip","file":metadata(&compressed)?,"uncompressed":metadata(&filename)?}));
                fs::remove_file(filename)?;
            } else {
                sql.push(json!({"engine":engine.name(),"file":metadata(&filename)?}));
            }
        }
        println!("    [metadata] Generate provenance, references and checksums");
        let sources = source_manifest(source, locales, tag)?;
        // Keep the calendar separate from place populations: the figures and
        // dates belong to a different statistical source and reference period.
        let mut references = Vec::new();
        if territory_languages.is_some() {
            crate::datasets::providers::validate()?;
            let schema = stage.join("providers.schema.json");
            fs::write(&schema, crate::datasets::providers::SCHEMA)?;
            references.push(json!({"key":"providers-schema","file":metadata(&schema)?}));
            let providers = stage.join("providers.json");
            fs::write(&providers, crate::datasets::providers::REGISTRY)?;
            references.push(json!({"key":"providers","file":metadata(&providers)?}));
        }
        if let Some(cartography) = &cartography {
            let report = super::release_quality::build(
                tag, snapshot, source, &catalog.cities, &cartography.boundaries, &sources,
            )?;
            let target = stage.join("quality.json");
            let mut writer = BufWriter::new(File::create(&target)?);
            serde_json::to_writer_pretty(&mut writer, &report)?;
            writer.write_all(b"\n")?;
            writer.flush()?;
            references.push(json!({"key":"quality","file":metadata(&target)?}));
        }
        if historical {
            let notice = stage.join("LICENSE-UNICODE.txt");
            fs::write(
                &notice,
                include_bytes!("../../../data/licenses/Unicode-3.0.txt"),
            )?;
            references.push(
                json!({"key":"unicode-license","spdx":"Unicode-3.0","file":metadata(&notice)?}),
            );
        }
        if let Some(path) = census_reference {
            let target = stage.join("census-countries.json");
            let mut census: Value = serde_json::from_reader(File::open(path)?)?;
            let countries = census["countries"]
                .as_array_mut()
                .ok_or_else(|| io::Error::other("Invalid census country index"))?;
            countries
                .retain(|row| row["country_code"] != crate::datasets::geography::GROUPED_SOURCE);
            let mut writer = BufWriter::new(File::create(&target)?);
            serde_json::to_writer_pretty(&mut writer, &census)?;
            writer.write_all(b"\n")?;
            writer.flush()?;
            references.push(json!({"key":"census-countries","file":metadata(&target)?}));
        }
        fs::write(stage.join("VERSION"), format!("{tag}\n"))?;
        let mut file = BufWriter::new(File::create(stage.join("manifest.json"))?);
        let mut manifest = json!({"schema_version":1,"tag":tag,"snapshot":snapshot,"locales":locales,"datasets":datasets,"sql":sql,"references":references,"sources":sources,
            "publication_view": {"id":"geo-catalog-public","grouped_country":{"source":crate::datasets::geography::GROUPED_SOURCE,"parent":crate::datasets::geography::GROUPED_DESTINATION},
                "reviewed_city_regions":crate::datasets::geography::REVIEWED_REGIONS.map(|(city,region)| json!({"city_id":city,"region_id":region})),
                "region_evidence":crate::datasets::geography::REGION_EVIDENCE},
            "relationships":{
                "continents.world_id":"worlds.id","countries.continent_code":"continents.code",
                "regions.country_code":"countries.code","cities.country_code":"countries.code",
                "cities.region_id":"regions.id","label_locales.language_code":"languages.code",
                "*.label.*":"label_locales.code"
            }
        });
        if cartography.is_some() {
            manifest["relationships"]["geographic_boundaries.country_code"] =
                json!("countries.code");
            manifest["cartography"] = json!({"source":"Natural Earth","version":crate::datasets::cartography::VERSION,"land_scale_denominator":crate::datasets::cartography::SCALE,"marine_scale_denominator":crate::datasets::cartography::MARINE_SCALE,"license":"Public domain","scope":"Approximate cartographic coastlines, administrative boundaries and named marine areas; not authoritative legal maritime delimitation"});
        }
        if historical {
            manifest["relationships"]["territory_currencies.currency_code"] =
                json!("currencies.code");
            manifest["relationships"]["territory_currencies.country_code"] =
                json!("countries.code");
            manifest["relationships"]["currencies.symbol.*"] = json!("label_locales.code");
            manifest["currency_history"] = json!({"source":"Unicode CLDR","attribution":"Copyright © 1991-2026 Unicode, Inc.","license":"Unicode-3.0","license_file":"LICENSE-UNICODE.txt","coverage_target_from":"1970-01-01","scope":"CLDR territory usage, not exchange rates or subnational usage"});
        }
        if language_statuses.is_some() {
            manifest["relationships"]["language_statuses.language_code"] = json!("languages.code");
            manifest["language_statuses"] = json!({"sources":["ISO 639-3/SIL","Glottolog"],"scope":"Independent language type, scope, vitality and source classification; historic location is not current usage"});
        }
        if plurals.is_some() {
            manifest["relationships"]["language_plural_schemas.language_code"] =
                json!("languages.code");
            manifest["relationships"]["language_plural_schemas.schema_id"] =
                json!("plural_schemas.id");
            manifest["relationships"]["language_grammar_features.language_code"] =
                json!("languages.code");
            manifest["plural_schemas"] = json!({"source":"Unicode CLDR","scope":"Cardinal and ordinal numeric rules and separate nominal grammatical features; no unsupported combinations are implied"});
        }
        if territory_languages.is_some() {
            manifest["relationships"]["territory_languages.country_code"] = json!("countries.code");
            manifest["relationships"]["territory_languages.language_code"] =
                json!("languages.code");
            manifest["territory_languages"] = json!({"sources":["Unicode CLDR","Glottolog"],"scope":"Independent source evidence; CLDR functional language population estimates, not native-speaker counts; Glottolog geographic associations without official status or estimates; null links denote unmatched source identifiers"});
        }
        if let Some(domains) = &domains {
            manifest["relationships"]["domain_extensions.country_code"] = json!("countries.code");
            manifest["domain_extensions"] = json!({"generated": domains.generated, "scope": "active IANA root delegations; normalized factual fields only; no registrar or manager data"});
        }
        if registrars.is_some() {
            manifest["domain_registrars"] = json!({"scope":"IANA registrar IDs and source status; no contact data or TLD authorization claims"});
        }
        if provider_directories.is_some() {
            manifest["relationships"]["domain_provider_directories.extension"] =
                json!("domain_extensions.name");
        }
        serde_json::to_writer_pretty(&mut file, &manifest)?;
        file.write_all(b"\n")?;
        file.flush()?;
        if crate::datasets::territory_languages::required(tag) {
            let mut files: Vec<_> = fs::read_dir(&stage)?
                .map(|entry| entry.map(|e| e.path()))
                .collect::<io::Result<_>>()?;
            files.sort();
            fs::write(stage.join("SHA256SUMS"), checksum_text(&files)?)?;
        }
        fs::rename(&stage, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&stage);
    }
    result?;
    Ok(())
}

/// Keep the same column names and keys in all engines. PostgreSQL additionally
/// exposes its native planar point; all engines expose the same label view.
pub(crate) fn verify_sql_for_rows(tables: &[Table], bundle: &Path, scratch: &Path) -> Result<()> {
    for engine in [Engine::Postgres, Engine::Sqlite, Engine::Mysql] {
        let file = format!("{}.sql", engine.name());
        let rendered = scratch.join(&file);
        dump(engine, tables, &rendered)?;
        let compressed = bundle.join(format!("{file}.gz"));
        let original = if compressed.is_file() {
            let decoded = scratch.join(format!("{file}.decoded"));
            let status = Command::new("gzip")
                .args(["-dc", "--"])
                .arg(&compressed)
                .stdout(Stdio::from(File::create(&decoded)?))
                .status()?;
            if !status.success() {
                return Err(io::Error::other("Cannot decompress SQL artifact").into());
            }
            decoded
        } else {
            bundle.join(&file)
        };
        let expected = metadata(&rendered)?;
        let actual = metadata(&original)?;
        if expected["bytes"] != actual["bytes"] || expected["sha256"] != actual["sha256"] {
            return Err(io::Error::other(format!(
                "{file} differs from the verified JSON datasets"
            ))
            .into());
        }
    }
    Ok(())
}

fn dump(engine: Engine, tables: &[Table], path: &Path) -> Result<()> {
    let mut f = BufWriter::new(File::create(path)?);
    let json = match engine {
        Engine::Postgres => "JSONB",
        Engine::Sqlite => "TEXT",
        Engine::Mysql => "JSON",
    };
    let mysql = if matches!(engine, Engine::Mysql) {
        " ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_bin"
    } else {
        ""
    };
    let point = if matches!(engine, Engine::Postgres) {
        ", position point GENERATED ALWAYS AS (point(longitude,latitude)) STORED"
    } else {
        ""
    };
    writeln!(
        f,
        "-- Geo Catalog reference data; see README.md and manifest.json for attribution."
    )?;
    match engine {
        Engine::Postgres => writeln!(
            f,
            "BEGIN;\nCREATE SCHEMA geo_catalog;\nSET search_path TO geo_catalog;"
        )?,
        Engine::Sqlite => writeln!(f, "PRAGMA foreign_keys=ON;\nBEGIN;")?,
        Engine::Mysql => writeln!(f, "SET NAMES utf8mb4;")?,
    };
    writeln!(
        f,
        "CREATE TABLE worlds (id VARCHAR(16) NOT NULL PRIMARY KEY, label {json} NOT NULL){mysql};"
    )?;
    writeln!(
        f,
        "CREATE TABLE continents (code VARCHAR(2) NOT NULL PRIMARY KEY, world_id VARCHAR(16) NOT NULL, label {json} NOT NULL, FOREIGN KEY(world_id) REFERENCES worlds(id)){mysql};"
    )?;
    writeln!(
        f,
        "CREATE TABLE countries (code VARCHAR(2) NOT NULL PRIMARY KEY, code3 VARCHAR(3) NOT NULL, geoname_id BIGINT NOT NULL, continent_code VARCHAR(2) NOT NULL, calling_code VARCHAR(3), label {json} NOT NULL, FOREIGN KEY(continent_code) REFERENCES continents(code)){mysql};"
    )?;
    writeln!(
        f,
        "CREATE TABLE regions (id BIGINT NOT NULL PRIMARY KEY, code VARCHAR(25) NOT NULL UNIQUE, country_code VARCHAR(2) NOT NULL, source_country_code VARCHAR(2), label {json} NOT NULL, UNIQUE(id,country_code), FOREIGN KEY(country_code) REFERENCES countries(code)){mysql};"
    )?;
    writeln!(
        f,
        "CREATE TABLE cities (id BIGINT NOT NULL PRIMARY KEY, country_code VARCHAR(2) NOT NULL, source_country_code VARCHAR(2), region_id BIGINT, latitude DOUBLE PRECISION NOT NULL CHECK(latitude BETWEEN -90 AND 90), longitude DOUBLE PRECISION NOT NULL CHECK(longitude BETWEEN -180 AND 180), population BIGINT NOT NULL, label {json} NOT NULL{point}, FOREIGN KEY(country_code) REFERENCES countries(code), FOREIGN KEY(region_id,country_code) REFERENCES regions(id,country_code)){mysql};"
    )?;
    writeln!(
        f,
        "CREATE TABLE languages (code VARCHAR(3) NOT NULL PRIMARY KEY, iso639_3 VARCHAR(3) NOT NULL UNIQUE, label {json} NOT NULL, scripts {json} NOT NULL, spoken BOOLEAN, written BOOLEAN, signed BOOLEAN){mysql};"
    )?;
    writeln!(
        f,
        "CREATE TABLE label_locales (code VARCHAR(35) NOT NULL PRIMARY KEY, language_code VARCHAR(3), FOREIGN KEY(language_code) REFERENCES languages(code)){mysql};"
    )?;
    if tables.iter().any(|t| t.name == "geographic_boundaries") {
        writeln!(
            f,
            "CREATE TABLE geographic_boundaries (id VARCHAR(120) NOT NULL PRIMARY KEY, kind VARCHAR(24) NOT NULL, classification VARCHAR(100) NOT NULL, source_feature_id BIGINT, source_country_code VARCHAR(2), country_code VARCHAR(2), source_version VARCHAR(16) NOT NULL, scale_denominator BIGINT NOT NULL, source TEXT NOT NULL, geometry {json} NOT NULL, FOREIGN KEY (country_code) REFERENCES countries(code)){mysql};"
        )?;
        writeln!(
            f,
            "CREATE INDEX geo_boundaries_country ON geographic_boundaries(country_code,kind);"
        )?;
    }
    if tables.iter().any(|t|t.name=="islands"){
        writeln!(f,"CREATE TABLE islands (id VARCHAR(120) PRIMARY KEY NOT NULL, kind VARCHAR(16) NOT NULL, name VARCHAR(255) NOT NULL, source_feature_id BIGINT, source_version VARCHAR(16) NOT NULL, scale_denominator BIGINT NOT NULL, source TEXT NOT NULL, geometry {json} NOT NULL){mysql};")?;
    }
    if tables.iter().any(|t| t.name == "marine_areas") {
        writeln!(
            f,
            "CREATE TABLE marine_areas (id VARCHAR(120) PRIMARY KEY NOT NULL, kind VARCHAR(16) NOT NULL, name VARCHAR(255) NOT NULL, source_feature_id BIGINT, source_version VARCHAR(16) NOT NULL, scale_denominator BIGINT NOT NULL, source TEXT NOT NULL, geometry {json} NOT NULL){mysql};"
        )?;
    }
    if tables.iter().any(|t| t.name == "language_statuses") {
        writeln!(
            f,
            "CREATE TABLE language_statuses (id VARCHAR(100) NOT NULL PRIMARY KEY, source VARCHAR(16) NOT NULL, source_language_code VARCHAR(35) NOT NULL, language_code VARCHAR(3), language_type VARCHAR(16), scope VARCHAR(16), vitality VARCHAR(32), classification {json}, FOREIGN KEY(language_code) REFERENCES languages(code)){mysql};"
        )?;
        writeln!(
            f,
            "CREATE INDEX geo_language_status ON language_statuses(language_code,source);"
        )?;
    }
    if tables.iter().any(|t| t.name == "plural_schemas") {
        writeln!(
            f,
            "CREATE TABLE plural_schemas (id VARCHAR(80) PRIMARY KEY NOT NULL, kind VARCHAR(8) NOT NULL CHECK(kind IN ('cardinal','ordinal')), rules {json} NOT NULL){mysql};"
        )?;
        writeln!(
            f,
            "CREATE TABLE language_plural_schemas (id VARCHAR(80) PRIMARY KEY NOT NULL, source_locale VARCHAR(35) NOT NULL, language_code VARCHAR(3), kind VARCHAR(8) NOT NULL, schema_id VARCHAR(80) NOT NULL, FOREIGN KEY(language_code) REFERENCES languages(code), FOREIGN KEY(schema_id) REFERENCES plural_schemas(id)){mysql};"
        )?;
        writeln!(
            f,
            "CREATE INDEX geo_language_plural ON language_plural_schemas(language_code,kind);"
        )?;
        writeln!(
            f,
            "CREATE TABLE language_grammar_features (id VARCHAR(100) PRIMARY KEY NOT NULL, source_locale VARCHAR(35) NOT NULL, language_code VARCHAR(3), targets VARCHAR(80) NOT NULL, features {json} NOT NULL, FOREIGN KEY(language_code) REFERENCES languages(code)){mysql};"
        )?;
        writeln!(
            f,
            "CREATE INDEX geo_language_grammar ON language_grammar_features(language_code);"
        )?;
    }
    if tables.iter().any(|t| t.name == "territory_languages") {
        writeln!(
            f,
            "CREATE TABLE territory_languages (id VARCHAR(190) NOT NULL PRIMARY KEY, source VARCHAR(16) NOT NULL, source_territory_code VARCHAR(3) NOT NULL, country_code VARCHAR(2), source_language_tag VARCHAR(35) NOT NULL, language_code VARCHAR(3), source_glottocode VARCHAR(16), source_language_name TEXT, source_level VARCHAR(16), source_category VARCHAR(64), official_status VARCHAR(24), population_percent DOUBLE PRECISION CHECK(population_percent BETWEEN 0 AND 100), literacy_percent DOUBLE PRECISION CHECK(literacy_percent BETWEEN 0 AND 100), writing_percent DOUBLE PRECISION CHECK(writing_percent BETWEEN 0 AND 100), source_references TEXT, FOREIGN KEY(country_code) REFERENCES countries(code), FOREIGN KEY(language_code) REFERENCES languages(code)){mysql};"
        )?;
        writeln!(
            f,
            "CREATE INDEX geo_territory_languages_country ON territory_languages(country_code,language_code);\nCREATE INDEX geo_territory_languages_language ON territory_languages(language_code,country_code);"
        )?;
    }
    if tables.iter().any(|t| t.name == "domain_extensions") {
        writeln!(
            f,
            "CREATE TABLE domain_extensions (name VARCHAR(63) PRIMARY KEY NOT NULL, unicode_label VARCHAR(255), kind VARCHAR(16) NOT NULL, country_code VARCHAR(2), FOREIGN KEY(country_code) REFERENCES countries(code)){mysql};"
        )?;
        writeln!(
            f,
            "CREATE INDEX geo_domain_extensions_country ON domain_extensions(country_code);"
        )?;
    }
    if tables.iter().any(|t| t.name == "domain_registrars") {
        writeln!(
            f,
            "CREATE TABLE domain_registrars (iana_id BIGINT PRIMARY KEY NOT NULL, name VARCHAR(255) NOT NULL, source_status VARCHAR(16) NOT NULL CHECK(source_status IN ('Accredited','Terminated'))){mysql};"
        )?;
        writeln!(
            f,
            "CREATE INDEX geo_domain_registrars_status ON domain_registrars(source_status);"
        )?;
    }
    if tables
        .iter()
        .any(|t| t.name == "domain_provider_directories")
    {
        writeln!(
            f,
            "CREATE TABLE domain_provider_directories (extension VARCHAR(63) NOT NULL PRIMARY KEY, source_url TEXT NOT NULL, source_label VARCHAR(255) NOT NULL, checked_on VARCHAR(10) NOT NULL, FOREIGN KEY(extension) REFERENCES domain_extensions(name)){mysql};"
        )?;
    }
    let money = tables.iter().any(|t| t.name == "currencies");
    if money {
        writeln!(
            f,
            "CREATE TABLE currencies (code VARCHAR(3) PRIMARY KEY NOT NULL, label {json} NOT NULL, symbol {json} NOT NULL, minor_unit_digits SMALLINT NOT NULL){mysql};"
        )?;
        writeln!(
            f,
            "CREATE TABLE territory_currencies (id VARCHAR(190) PRIMARY KEY NOT NULL, source_territory_code VARCHAR(3) NOT NULL, country_code VARCHAR(2), currency_code VARCHAR(3) NOT NULL, valid_from VARCHAR(10), valid_through VARCHAR(10), start_timezone VARCHAR(64), end_timezone VARCHAR(64), tender BOOLEAN NOT NULL, CHECK(valid_from <= valid_through), FOREIGN KEY(country_code) REFERENCES countries(code), FOREIGN KEY(currency_code) REFERENCES currencies(code)){mysql};"
        )?;
        writeln!(
            f,
            "CREATE INDEX geo_currency_on_date ON territory_currencies(country_code,valid_from,valid_through);"
        )?;
    }
    if matches!(engine, Engine::Mysql) {
        writeln!(f, "START TRANSACTION;")?;
    }
    for table in tables {
        let fields: Vec<_> = table.fields.split(',').collect();
        let rows = table
            .rows
            .as_array()
            .ok_or_else(|| io::Error::other("Invalid dataset"))?;
        for batch in rows.chunks(200) {
            writeln!(f, "INSERT INTO {} ({}) VALUES", table.name, table.fields)?;
            for (i, row) in batch.iter().enumerate() {
                if i > 0 {
                    f.write_all(b",\n")?;
                }
                f.write_all(b"(")?;
                for (i, field) in fields.iter().enumerate() {
                    if i > 0 {
                        f.write_all(b",")?;
                    }
                    let value = match &row[*field] {
                        Value::Null => "NULL".to_owned(),
                        Value::Bool(v) => {
                            if *v {
                                "TRUE".into()
                            } else {
                                "FALSE".into()
                            }
                        }
                        Value::Number(v) => v.to_string(),
                        Value::String(s) => engine.literal(s, false),
                        value => engine.literal(&serde_json::to_string(value)?, true),
                    };
                    f.write_all(value.as_bytes())?;
                }
                f.write_all(b")")?;
            }
            f.write_all(b";\n")?;
        }
    }
    writeln!(
        f,
        "CREATE INDEX geo_regions_country ON regions(country_code);\nCREATE INDEX geo_cities_country_region ON cities(country_code,region_id,id);\nCREATE VIEW localized_labels AS"
    )?;
    for (i, (table, key)) in [
        ("worlds", "id"),
        ("continents", "code"),
        ("countries", "code"),
        ("regions", "id"),
        ("cities", "id"),
        ("languages", "code"),
    ]
    .into_iter()
    .chain(money.then_some(("currencies", "code")))
    .enumerate()
    {
        if i > 0 {
            writeln!(f, "UNION ALL")?;
        }
        match engine {
            Engine::Postgres => writeln!(
                f,
                "SELECT '{table}' AS dataset, CAST(t.{key} AS TEXT) AS entity_key, j.key AS locale, j.value AS label FROM {table} t CROSS JOIN LATERAL jsonb_each_text(t.label) j"
            )?,
            Engine::Sqlite => writeln!(
                f,
                "SELECT '{table}' AS dataset, CAST(t.{key} AS TEXT) AS entity_key, j.key AS locale, j.value AS label FROM {table} t CROSS JOIN json_each(t.label) j"
            )?,
            Engine::Mysql => writeln!(
                f,
                "SELECT '{table}' AS dataset, CAST(t.{key} AS CHAR) AS entity_key, j.locale AS locale, JSON_UNQUOTE(JSON_EXTRACT(t.label, CONCAT('$.\"',j.locale,'\"'))) AS label FROM {table} t CROSS JOIN JSON_TABLE(JSON_KEYS(t.label),'$[*]' COLUMNS (locale VARCHAR(35) PATH '$')) j"
            )?,
        };
    }
    writeln!(f, ";\nCOMMIT;")?;
    f.flush()?;
    Ok(())
}

pub(crate) fn source_manifest(source: &Path, locales: &[String], tag: &str) -> Result<Vec<Value>> {
    let mut sources = Vec::new();
    for name in [
        "countryInfo.txt",
        "admin1CodesASCII.txt",
        "cities500.zip",
        "alternateNamesV2.zip",
    ] {
        sources.push(json!({"source":format!("{GEONAMES}{name}"),"license":"CC-BY-4.0","file":metadata(&source.join(name))?}));
    }
    for name in ["glottolog-languages.csv", "glottolog-values.csv"] {
        sources.push(
            json!({"source":GLOTTOLOG,"license":"CC-BY-4.0","file":metadata(&source.join(name))?}),
        );
    }
    for name in std::iter::once("cldr-supplementalData.xml".to_owned())
        .chain(locales.iter().map(|v| format!("cldr-{v}.xml")))
    {
        sources.push(
            json!({"source":CLDR,"license":"Unicode-3.0","file":metadata(&source.join(name))?}),
        );
    }
    if crate::datasets::territory_languages::required(tag) {
        sources.push(json!({"source":crate::datasets::language_statuses::SOURCE,"file":metadata(&source.join(crate::datasets::language_statuses::FILE))?,"reuse_scope":"ISO identifiers and factual scope/type classification; no source names or comments republished"}));
        for name in crate::datasets::plural_schemas::FILES {
            sources.push(
                json!({"source":CLDR,"license":"Unicode-3.0","file":metadata(&source.join(name))?}),
            );
        }
    }
    sources.push(
        json!({"source":crate::datasets::telephony::SOURCE,"version":crate::datasets::telephony::VERSION,
        "license":"Apache-2.0","file":metadata(&crate::datasets::telephony::snapshot())?}),
    );
    let domain_source = source.join(crate::datasets::domains::FILE);
    if crate::datasets::domains::required(tag) {
        sources.push(json!({
            "source": crate::datasets::domains::SOURCE,
            "file": metadata(&domain_source)?,
            "reuse_scope": "normalized factual delegation fields only; original bytes not distributed"
        }));
    }
    if crate::datasets::registrars::required(tag) {
        sources.push(json!({
            "source": crate::datasets::registrars::SOURCE,
            "license": "CC0-1.0",
            "license_url": crate::datasets::registrars::TERMS,
            "file": metadata(&source.join(crate::datasets::registrars::FILE))?,
            "reuse_scope": "assigned IANA registrar ID, registered name and source status only"
        }));
    }
    if crate::datasets::domains::required(tag) {
        sources.push(json!({
            "source": crate::datasets::provider_directories::REPOSITORY_PATH,
            "file": metadata(&crate::datasets::provider_directories::snapshot())?,
            "reuse_scope": "catalogue-authored links; upstream directory contents not included"
        }));
    }
    if crate::datasets::cartography::required(tag) {
        for (name, _, _) in crate::datasets::cartography::SOURCES {
            sources.push(json!({"source":format!("{}{}",crate::datasets::cartography::BASE,name),"version":crate::datasets::cartography::VERSION,"license":"Public domain","license_url":crate::datasets::cartography::LICENSE,"file":metadata(&source.join(name))?}));
        }
    }
    let mut assessments=super::freshness::upstream_assessments(locales,tag)?;
    let mut upstream = super::freshness::upstream_urls(locales, tag)?;
    for entry in &mut sources {
        let file = entry["file"]["path"]
            .as_str()
            .ok_or_else(|| io::Error::other("Source filename missing"))?;
        let url = upstream
            .remove(file)
            .ok_or_else(|| io::Error::other(format!("Source provenance not declared: {file}")))?;
        let assessment=assessments.remove(file).ok_or_else(||io::Error::other(format!("Missing source assessment: {file}")))?;
        entry["upstream_url"] = json!(url);
        entry["assessment"] = serde_json::to_value(assessment)?;
    }
    if !upstream.is_empty() {
        return Err(io::Error::other(
            "Upstream registry declares files missing from the source manifest",
        )
        .into());
    }
    Ok(sources)
}

fn metadata(path: &Path) -> Result<Value> {
    let mut file = File::open(path)?;
    let mut chunk = [0u8; 65536];
    let mut digest = Sha256::new();
    loop {
        let n = file.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        digest.update(&chunk[..n]);
    }
    Ok(
        json!({"path":path.file_name().and_then(|n| n.to_str()).ok_or_else(||io::Error::other("Invalid file path"))?,
        "bytes":file.metadata()?.len(),"sha256":hex(&digest.finalize())}),
    )
}

fn hex(data: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(data.len() * 2);
    for v in data {
        out.push(DIGITS[(v >> 4) as usize] as char);
        out.push(DIGITS[(v & 15) as usize] as char);
    }
    out
}

fn checksum_text(files: &[PathBuf]) -> Result<String> {
    let mut files = files.to_vec();
    files.sort();
    let mut text = String::new();
    for file in files {
        let data = metadata(&file)?;
        text.push_str(&format!(
            "{}  {}\n",
            data["sha256"].as_str().unwrap(),
            data["path"].as_str().unwrap()
        ));
    }
    Ok(text)
}

/// Keep the SQL release filenames tied to the engines used by the exporter.
pub(crate) fn sql_asset_names(tag: &str) -> impl Iterator<Item = String> {
    let extension = if crate::datasets::territory_languages::required(tag) {
        "sql.gz"
    } else {
        "sql"
    };
    [Engine::Postgres, Engine::Sqlite, Engine::Mysql]
        .into_iter()
        .map(move |engine| format!("{}.{extension}", engine.name()))
}

/// Select only manifest-listed artifacts and verify their export-time identity.
/// This catches stale/modified assets before preview or upload; it does not sign them.
pub fn release_files(dir: &Path, tag: &str, flat: bool) -> Result<Vec<PathBuf>> {
    let manifest = dir.join("manifest.json");
    let raw_manifest = fs::read(&manifest)?;
    let version = dir.join("VERSION");
    let raw_version = match fs::read(&version) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    crate::cli::terminal::verify_bundle_identity(&raw_manifest, raw_version.as_deref(), tag, flat)?;
    let data: Value = serde_json::from_slice(&raw_manifest)?;
    let mut files = vec![manifest];
    if raw_version.is_some() {
        files.push(version);
    }
    let mut seen = BTreeSet::from(["manifest.json", "VERSION"]);
    for list in ["datasets", "sql", "references"] {
        if list == "references" && data[list].is_null() {
            continue;
        }
        for asset in data[list]
            .as_array()
            .ok_or_else(|| io::Error::other("Missing exports"))?
        {
            let name = asset["file"]["path"]
                .as_str()
                .ok_or_else(|| io::Error::other("Invalid artifact"))?;
            if Path::new(name).file_name().and_then(|v| v.to_str()) != Some(name) {
                return Err(io::Error::other("Invalid artifact path").into());
            }
            if !seen.insert(name) {
                return Err(io::Error::other(format!("Duplicate artifact {name}")).into());
            }
            let file = dir.join(name);
            let actual = metadata(&file)?;
            if actual["bytes"] != asset["file"]["bytes"]
                || actual["sha256"] != asset["file"]["sha256"]
            {
                return Err(io::Error::other(format!(
                    "Artifact no longer matches the manifest: {name}"
                ))
                .into());
            }
            files.push(file);
        }
    }
    if crate::datasets::territory_languages::required(tag) {
        let sums = dir.join("SHA256SUMS");
        if fs::read_to_string(&sums)? != checksum_text(&files)? {
            return Err(io::Error::other("SHA256SUMS does not match the verified assets").into());
        }
        files.push(sums);
    }
    Ok(files)
}
