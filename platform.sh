#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
manifest=tools/Cargo.toml
export TMPDIR="$PWD/tmp"
operation=help
if (( $# )); then operation=$1; fi
case "$operation" in
    release) mkdir -p -- "$TMPDIR"; shift; exec cargo run --locked --quiet --manifest-path "$manifest" --bin geo-catalog-export -- release-flow "$@" ;;
    providers) shift; exec cargo run --locked --quiet --manifest-path "$manifest" --bin geo-catalog-export -- providers "$@" ;;
    export) shift; exec cargo run --locked --quiet --manifest-path "$manifest" --bin geo-catalog-export -- ci-export "$@" ;;
    verify) shift; exec cargo run --locked --quiet --manifest-path "$manifest" --bin geo-catalog-export -- ci-export --verify-only "$@" ;;
    calendar) exec cargo run --locked --quiet --manifest-path "$manifest" --bin geo-catalog-export -- "$@" ;;
    test) shift; exec cargo test --locked --manifest-path "$manifest" -- "$@" ;;
    help|-h|--help)
        printf '%s\n' 'GEO CATALOG' '' '  release     Prepare the next Git tag (GitHub Actions publishes assets)' '  export      Generate and validate a release bundle' '  verify      Verify an existing release bundle' '' 'Maintenance:' '  calendar    Review or refresh official source dates' '  providers   Validate providers [published-tag for live checks]' '  test        Run the Rust tests'
        ;;
    *) printf '%s\n' 'Unknown command. Run ./platform.sh help.' >&2; exit 2 ;;
esac
