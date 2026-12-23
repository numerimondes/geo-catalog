# Geo Catalog

Geo Catalog provides geographic and linguistic reference data, including territories, administrative divisions, cities, languages, currencies, international calling codes and internet domain extensions.

## What Geo Catalog provides

- Languages and their regional variants are linked to territories. The catalogue records official languages, documented language usage, writing systems, oral languages and language vitality.
- Cardinal and ordinal plural rules and grammatical features are catalogued separately and linked to languages.
- Currency records include historical periods of use, allowing applications to determine which currency was used in a territory on a given date.
- Countries and territories are linked to telephone calling codes, domain extensions and other geographic identifiers.
- All datasets are exported as JSON and SQL for PostgreSQL, SQLite and MySQL, with consistent identifiers and documented sources.
- A versioned provider registry lists distribution sources so applications can obtain the catalogue from alternative providers when necessary. SHA-256 checksums allow downloaded files to be verified.

<div class="photo-grid">
<figure>
  <img src="docs/assets/img/agadir-multilingual-sign.jpg" alt="Directional road signs in Arabic, Tifinagh and French in Agadir, Morocco" loading="lazy">
  <figcaption>Agadir, Morocco: Arabic, Tifinagh and French appear on a single road sign. Photo: <a href="https://commons.wikimedia.org/wiki/File:Agadir_Trilingual_Arabic-Berber-French_road_signs.jpg">AyourAchtouk</a> · <a href="https://creativecommons.org/licenses/by-sa/4.0/">CC BY-SA 4.0</a>.</figcaption>
</figure>
<figure>
  <img src="docs/assets/img/biel-bilingual-sign.jpg" alt="German and French street names on a sign in Biel/Bienne, Switzerland" loading="lazy">
  <figcaption>Biel/Bienne, Switzerland: a street has both a German and a French name. Photo: <a href="https://commons.wikimedia.org/wiki/File:Biel_Strassenschild_Badhausstrasse.png">Ark001</a> · <a href="https://creativecommons.org/licenses/by-sa/4.0/">CC BY-SA 4.0</a> (resized and converted to JPEG).</figcaption>
</figure>
</div>

## Use the catalogue

Start with [Download Geo Catalog](docs/content/00-getting-started/00-download.en.md), [Use JSON datasets](docs/content/00-getting-started/01-json.en.md) or [Import and query SQL](docs/content/00-getting-started/02-sql.en.md).

Pick a [GitHub Release](https://github.com/numerimondes/geo-catalog/releases) to download the versioned datasets and compressed SQL. The VERSION file identifies the export; manifest.json and SHA256SUMS bind its contents.

The JSON files are arrays. The same datasets are available as SQL for PostgreSQL, SQLite and MySQL. Country and currency codes and place IDs link the records across formats. Names are objects keyed by language, for example:

```json
{
  "code": "MA",
  "continent_code": "AF",
  "label": {
    "ar": "المغرب",
    "en": "Morocco",
    "es": "Marruecos",
    "fr": "Maroc"
  }
}
```

## Domains

The catalogue links each country to its extensions and, where available, to the extension’s official provider directory. IANA registrar IDs do not say which extensions a registrar can sell. See [Domain extensions and registrars](docs/content/10-references/02-domains.en.md).

## Reference

- [Datasets and join keys](docs/content/10-references/00-datasets.en.md)
- [Currencies and minor units](docs/content/10-references/01-currencies.en.md)
- [Domain extensions and registrars](docs/content/10-references/02-domains.en.md)
- [Sources and census dates](docs/content/10-references/03-sources.en.md)
- [Artifacts and verification](docs/content/80-artifacts.en.md)
- [CLI reference](docs/content/15-maintenance/00-cli.en.md)

## Release checks

The release command checks local and remote tags and asks for explicit confirmation. The GitHub Actions workflow downloads sources, builds the catalogue, verifies JSON and SHA-256, and test-imports SQL into PostgreSQL, SQLite and MariaDB before publishing.

Run `./platform.sh docs` to build the documentation from this README and the numbered Markdown files in `docs/content/`. The generated website is placed in `.github/pages/src/`.

## License

Geo Catalog's own tooling is licensed under [EPL-2.0](LICENSE). Third-party data keep their original terms. The manifest identifies the sources and their licences.
