#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
manifest=tools/Cargo.toml
export TMPDIR="$PWD/tmp"

# Keep presentation and dispatch here; catalogue and Git operations live in Rust.
bold= cyan= magenta= yellow= reset=
if [[ -t 1 && -z ${NO_COLOR:-} && ${CLICOLOR:-1} != 0 && ${TERM:-} != dumb ]]; then
    bold=$'\e[1m'; cyan=$'\e[36m'; magenta=$'\e[35m'; yellow=$'\e[33m'; reset=$'\e[0m'
fi
heading() { printf '\n%s%s%s\n' "$bold" "$1" "$reset"; }
entry() { printf '  %s%-18s%s %s\n' "$cyan" "$1" "$reset" "$2"; }
ask() { printf '%s%s%s [%s]: ' "$cyan" "$1" "$reset" "$2"; }
read_default() {
    ask "$2" "$3"
    local answer
    IFS= read -r answer || return 1
    printf -v "$1" '%s' "${answer:-$3}"
}
usage() {
    printf '%s%sGEO CATALOG%s\n' "$bold" "$magenta" "$reset"
    heading 'Recipes · local only'
    entry 'quick-export' 'Export a real source excerpt and show Fès'
    entry 'quick-release' 'Preview a release using real source data'
    entry 'test' 'Run the Rust tests'
    heading 'Datasets'
    entry 'export' 'Build versioned JSON and SQL in dist/'
    entry 'release' 'Preview assets; --publish uploads to an existing remote tag'
    entry 'calendar' 'Review source dates; --refresh downloads official sources'
    heading 'Git'
    entry 'tag' 'Preview an annotated tag; --create creates it locally'
    entry 'tag --push' 'Push an existing tag to origin (does not create a release)'
    printf '\nRun %s./platform.sh <command> --help%s for options, or use -i for the menu.\n' "$cyan" "$reset"
}
run() { exec cargo run --locked --quiet --manifest-path "$manifest" --bin "$1" -- "${@:2}"; }
if (( $# == 0 )); then usage; exit 0; fi
if [[ $1 == -i || $1 == --interactive ]]; then
    if (( $# != 1 )) || [[ ! -t 0 || ! -t 1 ]]; then
        printf "Interactive mode requires a terminal and no other arguments.\n" >&2; exit 2
    fi
    usage
    heading 'Choose a command'
    entry '1' 'Quick export'
    entry '2' 'Quick release preview'
    entry '3' 'Run tests'
    entry '4' 'Export a version'
    entry '5' 'Preview a release'
    entry '6' 'Preview a Git tag'
    ask 'Recipe' 'quit'
    IFS= read -r choice || exit 0
    case "$choice" in
        1) set -- quick-export ;;
        2) set -- quick-release ;;
        3) set -- test ;;
        4)
            read_default source 'Source directory' sources || exit 0
            read_default snapshot 'Source snapshot (YYYY-MM-DD)' "$(date +%F)" || exit 0
            read_default version 'Export version' v0.1.0 || exit 0
            set -- export --source "$source" --snapshot "$snapshot" --tag "$version"
            ;;
        5|6)
            read_default version 'Version' v0.1.0 || exit 0
            if [[ $choice == 5 ]]; then set -- release --tag "$version"
            else set -- tag --tag "$version"; fi
            ;;
        ''|q|quit) exit 0 ;;
        *) printf '%sUnknown option.%s\n' "$yellow" "$reset" >&2; exit 2 ;;
    esac
fi
case "$1" in
    help|-h|--help) usage ;;
    test) shift; exec cargo test --locked --manifest-path "$manifest" -- "$@" ;;
    tag) shift; run geo-catalog-tag "$@" ;;
    export|release|calendar) run geo-catalog-export "$@" ;;
    quick-export|quick-release)
        recipe=$1; shift
        if [[ ${1:-} == --help ]]; then
            printf 'Usage: ./platform.sh %s\nUses real sources from tmp/sources; outputs stay in tmp/.\n' "$recipe"
            exit 0
        fi
        if (( $# )); then printf 'This recipe takes no arguments.\n' >&2; exit 2; fi
        heading "Recipe · $recipe"
        run geo-catalog-export "$recipe"
        ;;
    *) usage >&2; exit 2 ;;
esac
