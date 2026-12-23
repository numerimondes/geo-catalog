# Import and query SQL

Download the compressed SQL file for your database from the selected Geo Catalog release. Verify it against `SHA256SUMS` before importing. Use a new database or schema dedicated to Geo Catalog.

## SQLite

```bash
gzip -dc sqlite.sql.gz | sqlite3 geo-catalog.sqlite
sqlite3 geo-catalog.sqlite
```

## PostgreSQL

```bash
createdb geo_catalog
gzip -dc postgresql.sql.gz | psql -v ON_ERROR_STOP=1 geo_catalog
```

## MySQL or MariaDB

```bash
mysql -e 'CREATE DATABASE geo_catalog'
gzip -dc mysql.sql.gz | mysql geo_catalog
```

Supply the appropriate connection and authentication options for your database server.

## Query countries and languages

The SQL exports share the same table names and relationships across database engines.

```sql
SELECT code, calling_code
FROM countries
WHERE code = 'MA';
```

### Territory-language relationships

To find documented language relationships for a territory:

```sql
SELECT DISTINCT l.code, l.iso639_3
FROM territory_languages AS t
JOIN languages AS l ON l.code = t.language_code
WHERE t.country_code = 'MA'
ORDER BY l.code;
```

### Localized names

For localized names, query the `localized_labels` view. A missing translation represents unavailable source data.

```sql
SELECT entity_key, label
FROM localized_labels
WHERE dataset = 'countries'
  AND locale = 'fr';
```

## Currency at a given date

```sql
SELECT currency_code
FROM territory_currencies
WHERE country_code = 'FR'
  AND valid_from <= '2001-01-01'
  AND (valid_through IS NULL OR valid_through >= '2001-01-01')
  AND tender = TRUE;
```

A territory may have more than one currency at a given date. See [Currencies and minor units](../10-references/01-currencies.en.md) for date semantics.
