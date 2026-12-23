#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
manifest=tools/Cargo.toml
export TMPDIR="$PWD/tmp"
# Respect terminal capability and the standard color opt-outs.
if [[ -t 1 && ! -v NO_COLOR && ${CLICOLOR:-1} != 0 && ${TERM:-} != dumb ]]; then
    title=$'\033[1;35m'; accent=$'\033[36m'; warning=$'\033[33m'; reset=$'\033[0m'
else
    title=; accent=; warning=; reset=
fi
operation=help
if (( $# )); then operation=$1; fi
case "$operation" in
    release) mkdir -p -- "$TMPDIR"; shift; exec cargo run --locked --quiet --manifest-path "$manifest" --bin geo-catalog-export -- release-flow "$@" ;;
    providers) shift; exec cargo run --locked --quiet --manifest-path "$manifest" --bin geo-catalog-export -- providers "$@" ;;
    export) shift; exec cargo run --locked --quiet --manifest-path "$manifest" --bin geo-catalog-export -- ci-export "$@" ;;
    verify) shift; exec cargo run --locked --quiet --manifest-path "$manifest" --bin geo-catalog-export -- ci-export --verify-only "$@" ;;
    calendar) exec cargo run --locked --quiet --manifest-path "$manifest" --bin geo-catalog-export -- "$@" ;;
    audit-geography) shift; exec node scripts/audit-geography.mjs "$@" ;;
    docs) shift; exec node scripts/build-docs.mjs "$@" ;;
    test) shift; exec cargo test --locked --manifest-path "$manifest" -- "$@" ;;
    help|-h|--help)
        printf '%sGEO CATALOG%s\n\n' "$title" "$reset"
        command_help() { printf '  %s%-11s%s %s\n' "$accent" "$1" "$reset" "$2"; }
        command_help release 'Choose and confirm a release tag (GitHub Actions publishes assets)'
        command_help export 'Generate and validate a release bundle'
        command_help verify 'Verify an existing release bundle'
        command_help docs 'Generate the standalone documentation HTML'
        printf '\n%sMaintenance:%s\n' "$title" "$reset"
        command_help calendar 'Review or refresh official source dates'
        command_help providers 'Validate providers [published-tag for live checks]'
        command_help audit-geography 'Audit place coordinates against pinned source geometry'
        command_help test 'Run the Rust tests'
        ;;
    *) printf '%sUnknown command.%s Run ./platform.sh help.\n' "$warning" "$reset" >&2; exit 2 ;;
esac
