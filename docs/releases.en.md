# Quality and releases

## Publish a release

Run ./platform.sh release in a terminal. The version comes from the committed dist/VERSION. Choose patch, minor or major; the lower version components reset when appropriate. The commit message is also the annotated tag message by default, unless you choose a separate message. Review and confirm before the tool changes dist/ or Git.

The tool reuses a matching prepared export only if its current local source fingerprints and files still match. Otherwise it rebuilds from tmp/sources/ with step-by-step progress. --bundle PATH can select a specific export, checks the public asset set, sizes and digests, and runs the TBR location-selector audit. It lists the recognised project files to include before confirmation, stages them with the verified dist/ bundle, and commits them, checks the committed bytes, tags the result and pushes the branch and tag atomically. Origin only receives the branch and annotated Git tag. There is no GitHub CLI or separate GitHub Release page: consumers download dist/ directly from the tag. No existing tag is moved or overwritten.

    ./platform.sh release
    ./platform.sh release minor --preview

A preview does not change dist/, Git or GitHub. Successful or cancelled releases clean only their own temporary files. If an operation fails, recovery files remain and the tool stops instead of attempting later steps. Source snapshots and the Rust target cache are never removed by release.

Publish only public reference data, its attribution, and release metadata. Do not include application or production data, personal records or credentials.

## Application consumers

The release starts with `manifest.json` (schema 1). Pin the intended tag and
verify the manifest against a SHA-256 received through a trusted channel.
Per-asset SHA-256 values and byte counts detect incomplete or modified files;
they do not establish who published the manifest.

The Best Recruit needs the JSON arrays `countries.json`, `regions.json` and
`cities.json`. It should validate the identifiers and their ownership links,
then replace the active catalogue only after the new one is fully valid.
Use an exact locale label when available and fall back to an existing source
label, never a fabricated translation. A missing region stays null. The
`census-countries.json` reference asset is separate from place populations
and is not required for a location selector. Do not execute SQL obtained
from a remote release in the application database.

A strict audit may flag gaps in the worldwide source. Review its report
before approving publication; non-strict export or preview is not a claim
of complete multilingual coverage.

The release audit checks real labels, row counts, unique IDs and country/region ownership. It does not require population data or a translation in every language.
