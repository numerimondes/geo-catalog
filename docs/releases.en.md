# Versions and verification

Geo Catalog publishes its data under `dist/` in Git tags. A tag contains one fixed version of the catalogue. New exports identify that version in `dist/VERSION`; older tags may use a versioned directory inside `dist/`.

## What the manifest tells you

`manifest.json` lists the included datasets, row counts, source fingerprints and checksums of each file. The file size and SHA-256 help detect an incomplete or changed download. A checksum from an untrusted download does not prove who published it; applications that pin a version can verify it against the manifest from a trusted commit.

Before publication, the release command compares online inputs with their local copies. A changed or unreachable source stops the release. It then checks the exported JSON and imports the SQL into isolated SQLite, PostgreSQL and MariaDB databases. The terminal shows the results before it asks for a commit message. A passed audit does not mean every language has a translation or every record has a population figure. The manifest identifies what was used for that release.

## Formats

JSON is the simplest choice when you only need a few datasets. The SQL exports make the same data available for PostgreSQL, SQLite and MySQL. See [Dataset reference](datasets.en.md) for the record keys and joins.
