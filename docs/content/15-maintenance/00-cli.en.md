# CLI reference

Geo Catalog's maintenance commands are available through [platform.sh](https://github.com/numerimondes/geo-catalog/blob/main/platform.sh). The scripts require Bash, Rust and Cargo for the data tools, and Node.js for documentation generation.

## Commands

| Command | Purpose |
| --- | --- |
| `./platform.sh help` | List the available commands |
| `./platform.sh docs` | Generate the documentation site |
| `./platform.sh export` | Generate and validate a release bundle |
| `./platform.sh verify` | Verify an existing release bundle |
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
