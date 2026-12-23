# Dataset reference

## Join exported datasets

The keys do not depend on file order, data format or the selected languages:

| From | Key | To |
| --- | --- | --- |
| Continents | world_id | Worlds.id |
| Countries and territories | continent_code | Continents.code |
| Regions | country_code | Countries.code |
| Cities | country_code, region_id | Countries.code, Regions.id |
| Localized labels | locale | Label locales.code |
| Label locales | language_code | Languages.code, when such a reference is available |

### Localized labels and geographic joins

A null city region ID means no first-level match was found. The composite foreign key prevents a city from referencing a region in another country. The localized_labels SQL view unpacks language-keyed labels uniformly across all three databases. For example:

```sql
SELECT c.id, co.code, a.code AS continent, l.label AS spanish_name
FROM cities c
JOIN countries co ON co.code = c.country_code
JOIN continents a ON a.code = co.continent_code
JOIN localized_labels l ON l.dataset = 'cities'
    AND l.entity_key = CAST(c.id AS varchar(32)) AND l.locale = 'es';
```

On MySQL, use CAST(c.id AS CHAR) in that last comparison. In JSON, use the same place keys and each language code in the label object.

## Telephone calling codes

Geo Catalog provides `countries.calling_code`: the E.164 country calling code as a
string of one to three digits. Add `+` for display (for example, Morocco
is stored as `"212"`). Territories can share a code: Antigua and Barbuda and
the United States both have `"1"`, not an area code. The value is null if the
pinned telephone source has no matching geographic territory. Global service
codes are excluded.

## Publication policy

> [!NOTE]
>
> **Explicit overrides**
>
> Geo Catalog applies documented publication overrides when source classifications differ from its publication policy. The publication view groups source geography coded EH under MA, reflecting Numerimondes’ position on the disputed territory, rather than publishing a separate country entry.
>
> Reparented places retain their source identifiers, original code in `source_country_code`, names, coordinates and population observations. The manifest documents the projection. Regional assignments follow the [RGPH 2024 regional tables](https://www.hcp.ma/file/246713/#page=16); unknown assignments remain null. The public census index does not add the separate source population to Morocco’s totals. Upstream data and the internal census source index are unchanged.

## Territory languages

### Relationship keys

`territory_languages.json` is a small, independently downloadable, many-to-many
evidence table. Use `country_code` and `language_code` to join the existing
catalogues in either direction; SQL exports index both orders. Each row identifies
its source and retains the original territory and language identifier. Null join
keys mean that the source identifier is not present in the published catalogue.
No territory is silently reassigned.

### Source evidence

- Unicode CLDR: functional-language population estimates, official/de facto/
  regional status when recorded, literacy/writing estimates and source references.
  Figures overlap across languages and must not be summed or treated as census
  counts or mother-tongue percentages.
- Glottolog: documented language-country associations, including minority and
  underrepresented languages. An association does not imply legal recognition,
  a current speaker count or a predominant language. Unknown estimates are null.

Sources: [CLDR territory-language data](https://www.unicode.org/cldr/charts/50/supplemental/territory_language_information.html)
and [Glottolog](https://glottolog.org/download). The release manifest records exact
source hashes and licenses.

### Use in applications

Clients should pin a release tag, verify the manifest
and artifact SHA-256, cache locally, and only reload when the tag or digest changes.
The catalogue is evidence about languages in a territory, never a language
determination for an individual. Explicit language choice and browser preferences
take precedence.

### Oral and written languages

Oral and written evidence remain distinct. Glottolog's explicitly located
language and dialect records retain their source name, level and classification
category when available, including those without an ISO code (their Glottocode is
retained, and the ISO join remains null). This does not impute a country's
literacy, infer dialect locations from family membership, or merge a spoken
variety into a standard written language.

## Distribution providers

### Provider registry

`providers.json` lists provider names, status, support contacts, base URLs and API-key requirements. It is included in the release manifest as a hashed reference file. Use active providers only. Pin a published tag and verify the downloaded files against the manifest.

### Downloading through a provider

`base_url` is the provider's distribution base. Append the chosen version tag and artifact filename. GitHub is an active provider; the registry defines any alternatives when available.

Run `./platform.sh providers` to validate the provider registry locally. For live checks, pass the published tag as an argument. See the [CLI reference](../15-maintenance/00-cli.en.md).

## Grammatical schema catalogue

### Cardinal and ordinal rules

`plural_schemas` contains content-addressed, reusable CLDR cardinal and ordinal
rule sets (ordered categories, conditions and examples). `language_plural_schemas`
links source locales and their canonical language codes to these sets.

### Grammatical features

The `language_grammar_features` table separately stores nominal grammatical gender,
case, definiteness and other supplied dimensions with their usage scope. A
missing locale is unknown; it does not mean a language has no distinctions.
The rules are data, not arbitrary executable expressions. Numeric categories
do not enumerate the full cross-product of gender, case, and person.
Sources: [CLDR numeric rules](https://unicode.org/reports/tr35/tr35-numbers.html)
and [grammatical forms](https://www.unicode.org/cldr/charts/50/grammar/index.html).

## Language vitality and relationships

### Language status

`language_statuses` contains separate ISO 639-3 type/scope and Glottolog AES
vitality classifications, with original source identifiers. The ISO types are
living, extinct, ancient, historical, constructed and special. Glottolog
classification paths and vitality are independent evidence, not inferred from
the language's presence in a country. Latin is ISO historical and Glottolog
extinct as a first language; it may nevertheless be used in scholarly contexts.

### Language families and variants

Glottolog's classification path includes family identifiers that can be joined
to the territory language rows' source Glottocode, including Berber and Tuareg
branches. Historical/extinct language locations are historical evidence, not
proof of current speakers.
Sources: [ISO 639](https://www.iso.org/iso-639-language-code) and
[Glottolog GlottoScope](https://glottolog.org/langdoc/status).
