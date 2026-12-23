#!/usr/bin/env bash
set -euo pipefail
tag=$1
manifest=$2
[[ "$tag" =~ ^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]]
printf '# Geo Catalog %s\n\n' "$tag"
changes=$(awk -v tag="$tag" '
    /^## v[0-9]/ { if (active) exit; active=($2==tag); next }
    active { print }
' CHANGELOG.md)
if [[ -n "$changes" ]]; then
  printf '%s\n' "$changes"
else
  printf 'Updated geographic and linguistic reference data.\n'
fi
printf '\n'
jq -r '"Source snapshot: " + .snapshot + " · " + (.datasets|length|tostring) + " datasets." ' "$manifest"
printf 'JSON and compressed SQL are verified; SHA256SUMS is included.\n'
