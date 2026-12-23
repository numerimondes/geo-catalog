# CLI reference

Geo Catalog's maintenance commands are available through [platform.sh](https://github.com/numerimondes/geo-catalog/blob/main/platform.sh). The scripts require Bash, Rust and Cargo for the data tools, and Node.js for documentation generation.

## Commands

| Command | Purpose |
| --- | --- |
| `./platform.sh help` | List the available commands |
| `./platform.sh docs` | Generate the documentation site |
| `./platform.sh export` | Generate and validate a release bundle |
| `./platform.sh verify` | Verify an existing release bundle |
| `./platform.sh audit-geography` | Reproduce geographic consistency checks against pinned inputs |
| `./platform.sh test` | Run the Rust tests |
| `./platform.sh providers` | Validate the provider registry |
| `./platform.sh calendar` | Review official source dates |
| `./platform.sh release` | Choose and confirm a release version |

## Build or verify a bundle

Set `TAG` to the version you are building or verifying.

```bash
./platform.sh export --tag "$TAG" --out tmp/ci-dist
./platform.sh verify --tag "$TAG" --out tmp/ci-dist
```

## Reproduce the geographic audit

Use the original pinned inputs and run the repository's geographic audit:

```bash
./platform.sh audit-geography \
  --data-dir dist \
  --source-dir tmp/sources \
  --out tmp/geographic-audit
```

The audit writes a summary by territory and a machine-readable list of coordinate exceptions. The audited files were identified by the following SHA-256 digests:

| Input | SHA-256 |
| --- | --- |
| cities.json | `da33cb78156bb9c3a392ed2977f8eb5de2f9f7d6d60d652ebb66acdd93075336` |
| cities500.zip | `455541efa7c0eeb829a28f44a4068288f1e4aa67786aaf1091ca798a1f4efd10` |
| ne_10m_admin_0_countries.geojson | `239eec57ac17f100a11e2536cffc56752c318b50ae765b0918ff7aab4ce8f255` |

## Publish a release

```bash
./platform.sh release
```

Choose patch, minor or major. The tool checks tags on GitHub and locally, reports any unpublished local tags, and asks for confirmation before creating or pushing a tag. The actual published artifacts are produced by GitHub Actions.

To preview without publication:

```bash
./platform.sh release patch --preview
```

## Build documentation

```bash
./platform.sh docs
```

The generated HTML website is written to `.github/pages/src/`.

Windows users can download and consume the same JSON or SQL files without running the maintenance CLI. The CLI itself runs in Bash, including WSL or Git Bash with the necessary tools installed.
