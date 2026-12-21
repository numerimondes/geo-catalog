# Geo Catalog

Geo Catalog publishes reference datasets, not an application. It starts with Earth and continents and includes countries and territories, administrative regions, cities, languages, and label locales. Each label is an object keyed by language code.

    {"code":"MA","continent_code":"AF","label":{"ar":"المغرب","en":"Morocco","es":"Marruecos","fr":"Maroc"}}

Boundaries between inputs and outputs:

- Source extracts are obtained independently and live outside the repository, for example in sources/.
- tools/ contains the Rust exporter and its tests.
- platform.sh launches separate Rust export/release and Git tag tools. Run it without arguments for help, or pass -i / --interactive for the menu.
- dist/vMAJOR.MINOR.PATCH/ contains versioned exports and a manifest. A GitHub release attaches those same files to its tag.

## Documentation

- [Sources and refresh](docs/sources.en.md)
- [Datasets and join keys](docs/datasets.en.md)
- [Quality and releases](docs/releases.en.md)

## Export and verify locally

    ./platform.sh quick-export
    ./platform.sh quick-release
    ./platform.sh export --source sources --snapshot YYYY-MM-DD --tag v0.1.0
    ./platform.sh release --tag v0.1.0
    ./platform.sh test

Place the real source files in `tmp/sources/` with their source snapshot date (YYYY-MM-DD) in `tmp/sources/snapshot-date.txt`. The quick recipes export a joinable excerpt around Fès from those files. Recipes and tests write only their temporary work to `tmp/`, which is ignored by Git. They never generate sample values, write to the project’s `dist/`, or create repository tags.

Default label languages are English, French, Arabic, Spanish and Hebrew. Pass --langs en,fr,ar,es to export just that set. Each JSON file is a standard JSON array, not JSON Lines. Complete SQL exports are generated for PostgreSQL, SQLite and MySQL 8+ (the MySQL format also uses features present in MariaDB 10.6+). PostgreSQL sets the geo_catalog schema and additionally provides the native planar point (longitude, latitude); it is not a geodesic distance type.
