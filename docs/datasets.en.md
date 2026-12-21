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

A null city region ID means no first-level match was found. The composite foreign key prevents a city from referencing a region in another country. The localized_labels SQL view unpacks language-keyed labels uniformly across all three databases. For example:

    SELECT c.id, co.code, a.code AS continent, l.label AS spanish_name
    FROM cities c
    JOIN countries co ON co.code = c.country_code
    JOIN continents a ON a.code = co.continent_code
    JOIN localized_labels l ON l.dataset = 'cities'
        AND l.entity_key = CAST(c.id AS varchar(32)) AND l.locale = 'es';

On MySQL, use CAST(c.id AS CHAR) in that last comparison. In JSON, use the same place keys and each language code in the label object.

## Telephone calling codes

New exports include `countries.calling_code`: the E.164 country calling code as a
string of one to three digits. Add `+` for display (for example, Morocco
is stored as `"212"`). Territories can share a code: Antigua and Barbuda and
the United States both have `"1"`, not an area code. The value is null if the
pinned telephone source has no matching geographic territory. Global service
codes are excluded. The previous v0.1.0 export does not contain this field.

## Public geography view

From v0.1.2, the publication view groups source geography coded EH under MA
rather than publishing a separate country row. Reparented places retain their
source identifiers, original code in `source_country_code`, names, coordinates
and population observations. The manifest documents the projection. Regional
assignments for Dakhla and Laâyoune follow the [RGPH 2024 regional tables](https://www.hcp.ma/file/246713/#page=16);
other rows keep existing verified source links, if present, or no region. The
public census index omits the separate source entry without folding those
observations into Morocco's totals. Upstream extracts and the internal census
source index are unchanged.
