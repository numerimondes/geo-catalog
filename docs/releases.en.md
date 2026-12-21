# Quality and releases

## Strict verification

`export --strict` audits source-derived rows before creating the version directory.
`release --strict` audits existing export files before a preview or upload.
The full report lives under `tmp/quality-*/missing-data.json`: it separates
blocking gaps (requested translations, population or required keys) from
advisory gaps (such as unknown language usage or an absent admin-1 match).
A zero GeoNames population is treated as unconfirmed, not as a measured zero.
Strict mode does not fill anything in.

## Release

Export first, review the public data, and commit the versioned files in dist/. Then run each operation separately:

    ./platform.sh tag v0.1.0                   # Guided in a terminal; otherwise preview
    ./platform.sh tag v0.1.0 --preview         # Preview without prompts
    ./platform.sh tag --tag v0.1.0 --create -i     # Create the local tag
    ./platform.sh tag --tag v0.1.0 --push -i       # Push the existing tag
    ./platform.sh release --tag v0.1.0           # Preview assets
    ./platform.sh release --tag v0.1.0 --publish -i

The last command uses an authenticated GitHub CLI and requires that the tag already exists on GitHub. It never creates or pushes a tag. Use --yes instead of -i for explicitly confirmed automation. Release signing and automatic installation into an application are separate work, not part of this repository.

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

For the narrower location-selector contract, run
`./platform.sh release --tag v0.1.0 --strict --profile tbr`.
This checks real labels, row counts, unique IDs and country/region ownership.
It does not require population data or a translation in every language.
Omit the profile for the full global audit. Neither command publishes by
default.
