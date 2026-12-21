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

    ./platform.sh tag --tag v0.1.0                 # Preview only
    ./platform.sh tag --tag v0.1.0 --create -i     # Create the local tag
    ./platform.sh tag --tag v0.1.0 --push -i       # Push the existing tag
    ./platform.sh release --tag v0.1.0           # Preview assets
    ./platform.sh release --tag v0.1.0 --publish -i

The last command uses an authenticated GitHub CLI and requires that the tag already exists on GitHub. It never creates or pushes a tag. Use --yes instead of -i for explicitly confirmed automation. Release signing and automatic installation into an application are separate work, not part of this repository.

Publish only public reference data, its attribution, and release metadata. Do not include application or production data, personal records or credentials.
