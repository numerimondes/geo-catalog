# Dataset reference

Geo Catalog combines independent source datasets into a consistent reference catalogue. Published identifiers establish relationships across geography, languages, currencies and domain records. Each dataset addresses a specific problem and has a documented source and scope.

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

## Individual datasets

Each dataset addresses a distinct problem, preserves source evidence and exposes stable keys. Expand an entry to see its rationale, structure, sources and limitations.

:::: tabs {titles-only}

### Geography

::: collapsible Worlds {icon=globe}

Provide a common geographic root for the catalogue.

**Problem.** Continents require a common parent to maintain an explicit geographic hierarchy rather than an implicit application-specific root.

**Method and structure.** `worlds.json` and `worlds` identify Earth using a stable `id` and localized `label`. Continents reference this identifier through `world_id`.

**Scope.** The catalogue describes Earth; it does not classify other planets.

| Field | Meaning |
| --- | --- |
| `id` | Primary key. Stable record identifier. |
| `label` | Names keyed by language or locale. |
:::

::: collapsible Continents {icon=globe}

Group countries and territories by continental identifiers.

**Problem.** Applications need common continent identifiers even when their display labels differ by language.

**Method and structure.** `continents.json` provides a continent `code`, localized `label` and `world_id`. The geographic hierarchy is joined with countries using `continent_code`.

**Sources and limits.** Geo Catalog's continental mapping is used with geographic source codes. It is a classification for the catalogue, not a definition of every possible continental convention.

| Field | Meaning |
| --- | --- |
| `code` | Primary key. Public reference code. |
| `world_id` | References worlds.id. |
| `label` | Names keyed by language or locale. |
:::

::: collapsible Countries and territories {icon=globe}

Identify geographic territories, names and international telephone codes.

**Problem.** Country names are not stable identifiers: translations, naming conventions and telephone numbering systems differ.

**Method and structure.** `countries.json` has `code`, `code3`, `geoname_id`, `continent_code`, `calling_code` and localized `label`. Use the two-letter code to join territory data.

**Sources.** GeoNames, Unicode CLDR and pinned libphonenumber territory metadata.

**Limits.** Calling codes are strings; prepend the plus sign for display. Several territories can share a code. Missing matches are null. See the [publication policy](00-datasets.en.md#publication-policy) for explicit overrides.

| Field | Meaning |
| --- | --- |
| `code` | Primary key. Public reference code. |
| `code3` | Three-letter country or territory code. |
| `geoname_id` | Source GeoNames identifier. |
| `continent_code` | References continents.code. |
| `calling_code` | International telephone calling code, without the plus sign. |
| `label` | Names keyed by language or locale. |
:::

::: collapsible Regions {icon=map}

Identify first-level administrative divisions.

**Problem.** Administrative structures vary between countries, and translated region names are not sufficient to identify a division uniquely.

**Method and structure.** `regions.json` retains GeoNames `id`, administrative `code`, parent `country_code`, source `source_country_code` and multilingual `label`.

**Source.** GeoNames administrative divisions and alternate names. Original source identifiers remain available when the published hierarchy is projected differently.

| Field | Meaning |
| --- | --- |
| `id` | Primary key. Stable record identifier. |
| `code` | Public reference code. |
| `country_code` | Published country or territory code; references countries.code. |
| `source_country_code` | Original geographic source code. |
| `label` | Names keyed by language or locale. |
:::

::: collapsible Cities {icon=map}

Identify settlements and their geographic relationships.

**Problem.** Cities with the same name may exist in different regions or countries; population and coordinates cannot be inferred from names.

**Method and structure.** `cities.json` stores `id`, `country_code`, `source_country_code`, `region_id`, latitude, longitude, population and multilingual `label`. Region joins are checked against the country.

**Sources and limits.** GeoNames cities500 and alternate names. Coverage is not exhaustive; population values are source observations rather than independent real-time estimates. Missing regional matches remain null.

| Field | Meaning |
| --- | --- |
| `id` | Primary key. Stable record identifier. |
| `country_code` | Published country or territory code; references countries.code. |
| `source_country_code` | Original geographic source code. |
| `region_id` | First-level administrative region identifier, where matched. |
| `latitude` | Geographic latitude in decimal degrees. |
| `longitude` | Geographic longitude in decimal degrees. |
| `population` | Population observation from the source. |
| `label` | Names keyed by language or locale. |
:::

::: collapsible Geographic boundaries {icon=map}

Versioned coastlines, administrative boundaries and territory polygons.

**Problem.** A city coordinate or a territory identifier does not describe the outline of a geographic area.

**Method and structure.** `geographic_boundaries.json` and `geographic_boundaries` preserve Natural Earth v5.1.1 geometries at 1:10 million scale. Polygon links use the catalogue's publication view; original source country codes remain available.

| Field | Meaning |
| --- | --- |
| `id` | Stable source feature identifier or geometry digest. |
| `kind` | Coastline, boundary, disputed boundary, or territory. |
| `classification` | Upstream cartographic classification. |
| `source_feature_id` | Natural Earth feature identifier, if present. |
| `source_country_code` | Original source code, if available. |
| `country_code` | Optional link to the public country catalogue. |
| `source_version` | Natural Earth release. |
| `scale_denominator` | Source scale denominator. |
| `source` | Pinned upstream GeoJSON URL. |
| `geometry` | GeoJSON line or polygon coordinates (WGS84 longitude, latitude). |

**Limits.** These geometries are cartographic, not legally authoritative boundary delineations. Natural Earth is public domain.

:::

::: collapsible Marine areas {icon=globe}

Named oceans, seas, bays, gulfs, straits and channels as geographic polygons.

**Problem.** Named marine geography is distinct from land territory and maritime jurisdiction.

**Method.** `marine_areas.json` and `marine_areas` preserve the public-domain Natural Earth v5.1.1 marine polygons at 1:50 million scale, source names, feature IDs, version and scale.

| Field | Meaning |
| --- | --- |
| `id` | Stable source feature identifier. |
| `kind` | Ocean, sea, bay, gulf, strait, channel, reef, sound or river (source classification). |
| `name` | Source geographic name. |
| `source_feature_id` | Natural Earth feature identifier. |
| `source_version` | Natural Earth release. |
| `scale_denominator` | Source scale denominator. |
| `source` | Pinned source URL. |
| `geometry` | GeoJSON polygon or multipolygon. |

**Limits.** Not exclusive economic zones, territorial waters, navigation charts or bathymetry.

:::

::: collapsible Islands and island groups {icon=map}

Named islands and island groups as geographic polygons.

**Problem.** A country or city code does not identify whether a settlement lies on a documented island.

**Method.** `islands.json` and `islands` preserve Natural Earth v5.1.1 named island and island-group polygons (1:10 million), with stable IDs, names, upstream feature identifiers, source version and geometry. Point-in-polygon matching can identify cities on documented islands.

**Limits.** The coverage is not exhaustive. A missing polygon match is not proof that a city is on the mainland.

:::

### Languages and localization

::: collapsible Languages {icon=language}

Identify languages independently of their geography, script and usage.

**Problem.** A language may be spoken in many territories, written in different scripts, or have different usage classifications. Its name does not establish any of these facts.

**Method and structure.** `languages.json` provides `code`, `iso639_3`, translated `label`, `scripts` and separate `spoken`, `written` and `signed` fields.

**Sources and limits.** GeoNames ISO language codes, CLDR script evidence and Glottolog classifications. Unknown evidence remains null; a writing system does not establish literacy or individual language proficiency.

| Field | Meaning |
| --- | --- |
| `code` | Primary key. Public reference code. |
| `iso639_3` | ISO 639-3 language identifier. |
| `label` | Names keyed by language or locale. |
| `scripts` | Documented writing system identifiers. |
| `spoken` | Documented spoken-language classification. |
| `written` | Documented written-language classification. |
| `signed` | Documented sign-language classification. |
:::

::: collapsible Label locales {icon=language}

Connect localized names to language and locale identifiers.

**Problem.** A language identifier and a locale identifier are not interchangeable. Regional and script variants may have distinct labels.

**Method and structure.** `label_locales.json` maps each label locale `code` to its `language_code` where a reliable join is available. JSON label objects use locale keys; the SQL `localized_labels` view exposes them consistently.

**Limits.** Unmatched locale codes are retained and their language join remains null. Missing translations are not fabricated.

| Field | Meaning |
| --- | --- |
| `code` | Primary key. Public reference code. |
| `language_code` | Published language code; references languages.code where matched. |
:::

::: collapsible Territory languages {icon=language}

Document where languages and their regional variants are used.

**Problem.** Territory-language relationships are many-to-many. Official status, oral usage, literacy and speaker estimates differ, and a single language field on a country loses that evidence.

**Method and structure.** `territory_languages.json` records source-specific relationships. Join `country_code` and `language_code` in either direction. Source territory codes, language tags, Glottocodes, source names, level and source category are retained.

**Source evidence.** [Unicode CLDR](https://www.unicode.org/cldr/charts/50/supplemental/territory_language_information.html) supplies documented functional-language population, status and literacy/writing estimates. [Glottolog](https://glottolog.org/download) supplies documented country-language associations, including minority languages and dialects.

**Limits.** CLDR language estimates can overlap and are not a census or mother-tongue percentages. Glottolog associations do not imply official recognition or a current number of speakers. A language without an ISO mapping remains identifiable by its source Glottocode; null keys and unknown estimates stay explicit. Do not infer an individual's language from their country.

| Field | Meaning |
| --- | --- |
| `id` | Primary key. Stable record identifier. |
| `source` | Originating reference source. |
| `source_territory_code` | Original territory identifier from the source. |
| `country_code` | Published country or territory code; references countries.code. |
| `source_language_tag` | Original language or locale tag. |
| `language_code` | Published language code; references languages.code where matched. |
| `source_glottocode` | Source Glottolog identifier. |
| `source_language_name` | Language name as supplied by the source. |
| `source_level` | Source classification level. |
| `source_category` | Source classification category. |
| `official_status` | Documented official or functional status. |
| `population_percent` | Reported language-use population percentage, if known. |
| `literacy_percent` | Reported literacy estimate, if known. |
| `writing_percent` | Reported writing estimate, if known. |
| `source_references` | References carried by the source evidence. |
:::

::: collapsible Language statuses {icon=language}

Keep language classifications and vitality evidence separate.

**Problem.** A language's ISO type and its vitality are different observations. An ancient or historical language may remain in scholarly use, and an association with a territory does not establish living speakers.

**Method and structure.** `language_statuses.json` retains `source`, `source_language_code`, `language_code`, `language_type`, `scope`, `vitality` and `classification`. ISO types and Glottolog classifications are independent records.

**Sources.** [ISO 639](https://www.iso.org/iso-639-language-code) and [Glottolog GlottoScope](https://glottolog.org/langdoc/status). Classification paths support family and variant relationships, including Berber and Tuareg branches.

**Limits.** Unknown or historical locations must not be treated as present-day speaker evidence.

| Field | Meaning |
| --- | --- |
| `id` | Primary key. Stable record identifier. |
| `source` | Originating reference source. |
| `source_language_code` | Language identifier used by the originating source. |
| `language_code` | Published language code; references languages.code where matched. |
| `language_type` | ISO language type where supplied. |
| `scope` | ISO language scope where supplied. |
| `vitality` | Source vitality classification where supplied. |
| `classification` | Source language classification or family path. |
:::

::: collapsible Plural schemas {icon=language}

Store reusable cardinal and ordinal number-selection rules.

**Problem.** Applications cannot implement pluralization by assuming every language uses a singular and plural form. Several locales may share identical number-selection rules.

**Method and structure.** `plural_schemas.json` stores content-addressed `id`, `kind` (cardinal or ordinal) and ordered `rules` with conditions and examples. Reusable schemas avoid duplicating equivalent rule sets.

**Source.** [CLDR numeric rules](https://unicode.org/reports/tr35/tr35-numbers.html).

**Limits.** Rules are descriptive data, not executable code. Numeric categories do not enumerate grammatical gender and case combinations.

| Field | Meaning |
| --- | --- |
| `id` | Primary key. Stable record identifier. |
| `kind` | Category of domain extension or numeric rule. |
| `rules` | Ordered numeric selection rules and examples. |
:::

::: collapsible Language plural schemas {icon=language}

Relate individual languages and locales to plural rule sets.

**Problem.** A reusable plural schema has no language-specific meaning unless its relationship to the relevant locale is stored explicitly.

**Method and structure.** `language_plural_schemas.json` provides `id`, `source_locale`, `language_code`, `kind` and `schema_id`. Join the schema ID to `plural_schemas` to retrieve the applicable rules.

**Sources and limits.** CLDR cardinal and ordinal rule assignments. An unmatched locale retains its source identifier; missing assignments do not establish a default grammatical behavior.

| Field | Meaning |
| --- | --- |
| `id` | Primary key. Stable record identifier. |
| `source_locale` | Locale identifier from the original source. |
| `language_code` | Published language code; references languages.code where matched. |
| `kind` | Category of domain extension or numeric rule. |
| `schema_id` | References plural_schemas.id. |
:::

::: collapsible Language grammatical features {icon=language}

Record nominal gender, case, definiteness and other grammatical dimensions.

**Problem.** Plural categories alone cannot encode the grammatical variations needed to form localized messages correctly.

**Method and structure.** `language_grammar_features.json` provides `source_locale`, `language_code`, `targets` and `features`, separately from number-selection schemas.

**Source.** [CLDR grammatical features](https://www.unicode.org/cldr/charts/50/grammar/index.html).

**Limits.** An absent locale or feature is unknown rather than proof that a language has no such distinction. The dataset does not generate every possible inflected phrase.

| Field | Meaning |
| --- | --- |
| `id` | Primary key. Stable record identifier. |
| `source_locale` | Locale identifier from the original source. |
| `language_code` | Published language code; references languages.code where matched. |
| `targets` | The grammatical targets to which the features apply. |
| `features` | Structured grammatical dimensions and values. |
:::

### Currencies

::: collapsible Currencies {icon=currency}

Describe currencies independently of where and when they are used.

**Problem.** Currency symbols can be ambiguous, localized names differ, and minor-unit precision is not the same for every currency.

**Method and structure.** `currencies.json` provides `code`, localized `label`, `symbol` and `minor_unit_digits`. Use the currency code as the identifier.

**Source and limits.** Unicode CLDR currency metadata. Exchange rates are not part of this catalogue. See [Currencies and minor units](01-currencies.en.md).

| Field | Meaning |
| --- | --- |
| `code` | Primary key. Public reference code. |
| `label` | Names keyed by language or locale. |
| `symbol` | Currency symbols by locale. |
| `minor_unit_digits` | Number of decimal places for currency minor units. |
:::

::: collapsible Territory currencies {icon=currency}

Associate currencies with territories and periods of use.

**Problem.** Currency usage changes over time, and a territory may have more than one legal tender currency at the same date.

**Method and structure.** `territory_currencies.json` relates `country_code` and `currency_code`, retaining `source_territory_code`, `valid_from`, `valid_through`, time zones and `tender`.

**Source and limits.** CLDR historical currency data. Dates are local calendar dates; unknown start or end dates are not invented. See [date semantics](01-currencies.en.md#look-up-a-currency-by-date).

| Field | Meaning |
| --- | --- |
| `id` | Primary key. Stable record identifier. |
| `source_territory_code` | Original territory identifier from the source. |
| `country_code` | Published country or territory code; references countries.code. |
| `currency_code` | References currencies.code. |
| `valid_from` | Inclusive start date of recorded usage, if known. |
| `valid_through` | Inclusive end date of recorded usage, if known. |
| `start_timezone` | Source time zone for the start date, when supplied. |
| `end_timezone` | Source time zone for the end date, when supplied. |
| `tender` | Whether the source identifies the currency as legal tender. |
:::

### Internet domains

::: collapsible Domain extensions {icon=network}

Identify top-level domain extensions and reliable territory relationships.

**Problem.** A generic top-level domain and a country-code top-level domain are not interchangeable; internationalized extensions also have encoded and Unicode forms.

**Method and structure.** `domain_extensions.json` stores `name`, `unicode_label`, `kind` and `country_code`.

**Source and limits.** IANA root-zone data. A generic extension is not mapped to a country merely because its registry is located there. Subdivisions of top-level domains and domain availability are excluded.

| Field | Meaning |
| --- | --- |
| `name` | Primary key. Source name or public identifier, depending on the dataset. |
| `unicode_label` | Unicode form of the domain label, when supplied. |
| `kind` | Category of domain extension or numeric rule. |
| `country_code` | Published country or territory code; references countries.code. |
:::

::: collapsible Domain registrars {icon=network}

Identify registrar records and their recorded IANA status.

**Problem.** Registrar names alone are not unique, and accreditation does not prove which particular extensions a registrar sells.

**Method and structure.** `domain_registrars.json` contains `iana_id`, `name` and `source_status`, including accredited and terminated entries.

**Source and limits.** IANA registrar ID register. Contact details, reserved IDs and extension-specific sales claims are not inferred.

| Field | Meaning |
| --- | --- |
| `iana_id` | Primary key. IANA registrar identifier. |
| `name` | Source name or public identifier, depending on the dataset. |
| `source_status` | Status recorded by the source. |
:::

::: collapsible Domain provider directories {icon=network}

Identify official sources for extension-specific provider information.

**Problem.** The general registrar register cannot establish which providers serve a given extension. Local registries may maintain distinct directories.

**Method and structure.** `domain_provider_directories.json` records `extension`, `source_url`, `source_label` and `checked_on`. Join the extension to `domain_extensions.name`.

**Source and limits.** Documented official registry websites or authorities. An absent directory means its source has not been verified; it does not mean no provider exists.

| Field | Meaning |
| --- | --- |
| `extension` | Primary key. References domain_extensions.name. |
| `source_url` | Official source URL. |
| `source_label` | Name or label of the official source. |
| `checked_on` | Date the directory was checked. |
:::

### Additional reference files

::: collapsible Census country index {icon=calendar}

Track the reference dates and publication sources of official censuses.

**Problem.** A census reference date, its publication date and an announced future census are distinct; none should be inferred from a preceding cycle.

**Method.** `census-countries.json` associates catalogue territory codes with documented census references and source evidence.

**Sources and limits.** UNSD census calendar and national statistical offices. Unknown dates remain unknown. See [Sources and census dates](03-sources.en.md).
:::

::: collapsible Distribution providers {icon=database}

Discover validated distribution sources for a selected release.

**Problem.** Applications should not depend on a single hard-coded distribution endpoint or rely on an unverified mirror.

**Method.** `providers.json` identifies each provider, its active status, support contacts, `base_url` and whether an API key is required. Append the published tag and artifact filename to the active provider's base URL.

**Verification.** The release manifest includes its digest. Use active providers, pin a version, and verify every download. Run `./platform.sh providers` to validate the registry locally; see the [CLI reference](../15-maintenance/00-cli.en.md).
:::

::::
