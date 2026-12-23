# Geo Catalog

Geo Catalog is an open reference catalogue for places, languages, calling codes and currencies. It includes countries and territories, regions and cities, with names in several languages where the sources provide them. It also records when currencies were used, so a lookup can answer for a specific date rather than just for today.

## Use the catalogue

Pick a [GitHub Release](https://github.com/numerimondes/geo-catalog/releases) to download the versioned datasets and compressed SQL, or inspect an older Git tag for legacy dist files. The VERSION file identifies the export; manifest.json and SHA256SUMS bind its contents.

The JSON files are arrays. The same datasets are available as SQL for PostgreSQL, SQLite and MySQL. Country and currency codes and place IDs link the records across formats. Names are objects keyed by language, for example:

    {"code":"MA","continent_code":"AF","label":{"ar":"المغرب","en":"Morocco","es":"Marruecos","fr":"Maroc"}}

## Domains

The catalogue links each country to its extensions and, where available, to the extension’s official provider directory. IANA registrar IDs do not say which extensions a registrar can sell. See [Domain extensions and registrars](docs/domains.en.md).

## Reference

- [Datasets and join keys](docs/datasets.en.md)
- [Currencies and minor units](docs/currencies.en.md)
- [Domain extensions and registrars](docs/domains.en.md)
- [Sources and census dates](docs/sources.en.md)
- [Versions and verification](docs/releases.en.md)

## Release checks

Before publishing a tag, the release command checks upstream sources and rebuilds the catalogue when inputs change. It checks the JSON and test-imports the SQL into PostgreSQL, SQLite and MariaDB before asking for confirmation.

## License

Geo Catalog's own tooling is licensed under [EPL-2.0](LICENSE). Third-party data keep their original terms. The manifest identifies the sources and their licences.
