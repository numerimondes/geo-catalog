# Download Geo Catalog

Geo Catalog is distributed as JSON datasets and compressed SQL files. You can use it in any programming language or database supported by the exports. No SDK is required.

Before relying on a release in production, read [Production readiness](03-production-readiness.en.md).

## Choose a version

Open [GitHub Releases](https://github.com/numerimondes/geo-catalog/releases), select a published version and download the files your application needs.

| File | Purpose |
| --- | --- |
| `countries.json` | Countries, territories, names and calling codes |
| `languages.json` | Languages, names and writing systems |
| `territory_languages.json` | Relationships between territories and languages |
| `currencies.json` | Currency names, symbols and minor units |
| `territory_currencies.json` | Currency usage periods |
| `sqlite.sql.gz` | Import all datasets into SQLite |
| `postgresql.sql.gz` | Import all datasets into PostgreSQL |
| `mysql.sql.gz` | Import all datasets into MySQL or MariaDB |
| `manifest.json` | Dataset metadata, provenance and hashes |
| `quality.json` | Source assessment, data-quality checks and unresolved exceptions (where available) |
| `SHA256SUMS` | File checksums |

## Download from the command line

Set `TAG` to a published version from GitHub Releases. Download the files and their checksum list:

```bash
TAG=v0.4.0
BASE="https://github.com/numerimondes/geo-catalog/releases/download/$TAG"

curl --fail --location --remote-name "$BASE/countries.json"
curl --fail --location --remote-name "$BASE/SHA256SUMS"
sha256sum --ignore-missing --check SHA256SUMS
```

The version above is an example. Pin the tag your application uses instead of silently switching versions.

> [!NOTE]
>
> **Use a local copy**
>
> Download and verify the required data when installing or updating your application. Use the local files or database during normal operations; do not download the full catalogue for every request.

## Next steps

- [Use JSON datasets](01-json.en.md)
- [Import and query SQL](02-sql.en.md)
- [Dataset reference](../10-references/00-datasets.en.md)
