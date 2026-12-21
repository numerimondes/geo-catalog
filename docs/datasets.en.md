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
