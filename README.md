# Geo Catalog

Geo Catalog publishes reference datasets, not an application. It starts with Earth and continents and includes countries and territories, administrative regions, cities, languages, and label locales. Each label is an object keyed by language code.

    {"code":"MA","continent_code":"AF","label":{"ar":"المغرب","en":"Morocco","es":"Marruecos","fr":"Maroc"}}

Boundaries between inputs and outputs:

- Source extracts are obtained independently and live outside the repository, for example in sources/.
- `tools/src/datasets/` contains the source adapters: geography, currencies, telephony, domains and census.
- `tools/src/pipeline/` validates data and writes JSON and SQL exports.
- `tools/src/cli/` contains the release command, terminal, local workspace and preview. Integration tests live in `tools/tests/`.
- platform.sh exposes one publishing command: release. It prepares and audits the export, then asks before committing and pushing.
- New releases keep one flat export in `dist/` with its `VERSION` and manifest. Git tags preserve the history. Earlier tags keep their original nested layout.

## Documentation

- [Sources and refresh](docs/sources.en.md)
- [Datasets and join keys](docs/datasets.en.md)
- [Quality and releases](docs/releases.en.md)
- [Domain extensions and registrars roadmap](docs/domains.en.md)
- [Currency history and minor units (v0.2.0)](docs/currencies.en.md)

## Export and verify locally

    ./platform.sh release
    ./platform.sh release minor --preview
    ./platform.sh test

Place real upstream snapshots in tmp/sources/ with their source date in tmp/sources/snapshot-date.txt. A preview leaves dist/ and Git unchanged. Release cleans only its own temporary files after completion; it preserves the input snapshots and Rust target cache.

Default label languages are English, French, Arabic, Spanish and Hebrew. Pass --langs en,fr,ar,es to export just that set. Each JSON file is a standard JSON array, not JSON Lines. Complete SQL exports are generated for PostgreSQL, SQLite and MySQL 8+ (the MySQL format also uses features present in MariaDB 10.6+). PostgreSQL sets the geo_catalog schema and additionally provides the native planar point (longitude, latitude); it is not a geodesic distance type.

## License

Original Geo Catalog tooling is licensed under [EPL-2.0](LICENSE). Third-party data keep their original terms. Each generated manifest identifies the upstream source and license, and CLDR-derived currency exports include the Unicode copyright and permission notice. None of the historical boundary data from CShapes are bundled.
