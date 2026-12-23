# Geo Catalog

Geo Catalog is an open reference catalogue for places, languages, calling codes and currencies. It includes countries and territories, regions and cities, with names in several languages where the sources provide them. It also records when currencies were used, so a lookup can answer for a specific date rather than just for today.

## What makes Geo Catalog different?

- **A country is not a language.** Languages and their regional variants are linked to territories using documented evidence, including oral usage, writing systems and official status where available.
- **More than a list of places.** Alongside geography, the catalogue includes international dialing codes, historical currency usage, domain extensions and registrar references, language vitality and grammatical rules.
- **A shared, interoperable reference.** Stable identifiers and relationships connect the same datasets in JSON, PostgreSQL, SQLite and MySQL; applications can consume them without maintaining separate lookup tables.
- **Verifiable and portable.** Each release records source provenance and SHA-256 checksums. Imports are tested against three databases, and the provider registry makes alternative distribution sources possible.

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

Pick a [GitHub Release](https://github.com/numerimondes/geo-catalog/releases) to download the versioned datasets and compressed SQL, or inspect an older Git tag for legacy dist files. The VERSION file identifies the export; manifest.json and SHA256SUMS bind its contents.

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

The catalogue links each country to its extensions and, where available, to the extension’s official provider directory. IANA registrar IDs do not say which extensions a registrar can sell. See [Domain extensions and registrars](docs/content/00-references/02-domains.en.md).

## Reference

- [Datasets and join keys](docs/content/00-references/00-datasets.en.md)
- [Currencies and minor units](docs/content/00-references/01-currencies.en.md)
- [Domain extensions and registrars](docs/content/00-references/02-domains.en.md)
- [Sources and census dates](docs/content/00-references/03-sources.en.md)
- [Versions and verification](docs/content/00-references/04-releases.en.md)

## Release checks

The release command checks local and remote tags and asks for explicit confirmation. The GitHub Actions workflow downloads sources, builds the catalogue, verifies JSON and SHA-256, and test-imports SQL into PostgreSQL, SQLite and MariaDB before publishing.

Run `./platform.sh docs` to generate a standalone HTML documentation viewer from this README and the numbered Markdown files in `docs/content/`.

## License

Geo Catalog's own tooling is licensed under [EPL-2.0](LICENSE). Third-party data keep their original terms. The manifest identifies the sources and their licences.
