//! Serialize one validated model into data-only release artifacts.
//!
//! SQL uses explicit dialect adapters. Values are encoded independently of SQL
//! escaping settings, so quotes and non-Latin names cannot alter a statement.
//! A release directory only becomes visible after all its artifacts are written.

use crate::catalog::{CLDR, Catalog, GEONAMES, GLOTTOLOG, Result};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, BufWriter, Read, Write},
    path::{Path, PathBuf},
};

struct Table {
    name: &'static str,
    title: [&'static str; 5],
    fields: &'static str,
    rows: Value,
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
    {
        locale_codes.extend(label.keys().map(String::as_str));
    }
    let label_locales: Vec<_> = locale_codes
        .into_iter()
        .map(|code| json!({"code":code,"language_code":languages.contains(code).then_some(code)}))
        .collect();
    let tables = [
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
            fields: "code,code3,geoname_id,continent_code,label",
            rows: json!(catalog.countries),
        },
        Table {
            name: "regions",
            title: ["Regions", "Régions", "المناطق", "Regiones", "אזורים"],
            fields: "id,code,country_code,label",
            rows: json!(catalog.regions),
        },
        Table {
            name: "cities",
            title: ["Cities", "Villes", "المدن", "Ciudades", "ערים"],
            fields: "id,country_code,region_id,latitude,longitude,population,label",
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
    let mut coverage = std::collections::BTreeMap::new();
    let path = out.join(tag);
    if path.exists() {
        return Err(io::Error::other(format!("{} already exists", path.display())).into());
    }
    fs::create_dir_all(out)?;
    let stage = out.join(format!(".{tag}.{}", std::process::id()));
    fs::create_dir(&stage)?;
    let result = (|| -> Result<()> {
        let mut datasets = Vec::new();
        for table in &tables {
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
        for engine in [Engine::Postgres, Engine::Sqlite, Engine::Mysql] {
            let filename = stage.join(format!("{}.sql", engine.name()));
            dump(engine, &tables, &filename)?;
            sql.push(json!({"engine":engine.name(),"file":metadata(&filename)?}));
        }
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
            sources.push(json!({"source":GLOTTOLOG,"license":"CC-BY-4.0","file":metadata(&source.join(name))?}));
        }
        for name in std::iter::once("cldr-supplementalData.xml".to_owned())
            .chain(locales.iter().map(|v| format!("cldr-{v}.xml")))
        {
            sources.push(
                json!({"source":CLDR,"license":"Unicode-3.0","file":metadata(&source.join(name))?}),
            );
        }
        // Keep the calendar separate from place populations: the figures and
        // dates belong to a different statistical source and reference period.
        let mut references = Vec::new();
        if let Some(path) = census_reference {
            let target = stage.join("census-countries.json");
            fs::copy(path, &target)?;
            references.push(json!({"key":"census-countries","file":metadata(&target)?}));
        }
        let mut file = BufWriter::new(File::create(stage.join("manifest.json"))?);
        serde_json::to_writer_pretty(
            &mut file,
            &json!({"schema_version":1,"tag":tag,"snapshot":snapshot,"locales":locales,"datasets":datasets,"sql":sql,"references":references,"sources":sources,
                "relationships":{
                    "continents.world_id":"worlds.id","countries.continent_code":"continents.code",
                    "regions.country_code":"countries.code","cities.country_code":"countries.code",
                    "cities.region_id":"regions.id","label_locales.language_code":"languages.code",
                    "*.label.*":"label_locales.code"
                }
            }),
        )?;
        file.write_all(b"\n")?;
        file.flush()?;
        fs::rename(&stage, &path)?;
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
        "CREATE TABLE countries (code VARCHAR(2) NOT NULL PRIMARY KEY, code3 VARCHAR(3) NOT NULL, geoname_id BIGINT NOT NULL, continent_code VARCHAR(2) NOT NULL, label {json} NOT NULL, FOREIGN KEY(continent_code) REFERENCES continents(code)){mysql};"
    )?;
    writeln!(
        f,
        "CREATE TABLE regions (id BIGINT NOT NULL PRIMARY KEY, code VARCHAR(25) NOT NULL UNIQUE, country_code VARCHAR(2) NOT NULL, label {json} NOT NULL, UNIQUE(id,country_code), FOREIGN KEY(country_code) REFERENCES countries(code)){mysql};"
    )?;
    writeln!(
        f,
        "CREATE TABLE cities (id BIGINT NOT NULL PRIMARY KEY, country_code VARCHAR(2) NOT NULL, region_id BIGINT, latitude DOUBLE PRECISION NOT NULL CHECK(latitude BETWEEN -90 AND 90), longitude DOUBLE PRECISION NOT NULL CHECK(longitude BETWEEN -180 AND 180), population BIGINT NOT NULL, label {json} NOT NULL{point}, FOREIGN KEY(country_code) REFERENCES countries(code), FOREIGN KEY(region_id,country_code) REFERENCES regions(id,country_code)){mysql};"
    )?;
    writeln!(
        f,
        "CREATE TABLE languages (code VARCHAR(3) NOT NULL PRIMARY KEY, iso639_3 VARCHAR(3) NOT NULL UNIQUE, label {json} NOT NULL, scripts {json} NOT NULL, spoken BOOLEAN, written BOOLEAN, signed BOOLEAN){mysql};"
    )?;
    writeln!(
        f,
        "CREATE TABLE label_locales (code VARCHAR(35) NOT NULL PRIMARY KEY, language_code VARCHAR(3), FOREIGN KEY(language_code) REFERENCES languages(code)){mysql};"
    )?;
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

/// Select only manifest-listed artifacts and verify their export-time identity.
/// This catches stale/modified assets before preview or upload; it does not sign them.
pub fn release_files(dir: &Path) -> Result<(String, Vec<PathBuf>)> {
    let manifest = dir.join("manifest.json");
    let data: Value = serde_json::from_reader(File::open(&manifest)?)?;
    if data["schema_version"] != 1 {
        return Err(io::Error::other("Unsupported release manifest schema").into());
    }
    let tag = data["tag"]
        .as_str()
        .ok_or_else(|| io::Error::other("Missing tag"))?
        .to_owned();
    let mut files = vec![manifest];
    let mut seen = BTreeSet::from(["manifest.json"]);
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
    Ok((tag, files))
}
