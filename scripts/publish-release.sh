#!/usr/bin/env bash
set -euo pipefail
tag=$1
[[ "$tag" =~ ^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]]
scripts/release-notes.sh "$tag" dist/manifest.json > release-notes.md
previous=$(git describe --tags --abbrev=0 "$tag^" 2>/dev/null || true)
if [[ -n "$previous" ]]; then
  gh api --paginate "repos/$GH_REPO/compare/$previous...$tag?per_page=100" \
    --jq '.commits[] | .author.login // empty' > contributor-logins.txt
  sort -u contributor-logins.txt | awk '/^[A-Za-z0-9][A-Za-z0-9-]*$/ && length($0)<=39' > contributors.txt
  if [[ -s contributors.txt ]]; then
    printf '\n## Contributors\n\n' >> release-notes.md
    sed 's/^/- @/' contributors.txt >> release-notes.md
  fi
fi
gh release create "$tag" --verify-tag --notes-file release-notes.md --title "Geo Catalog $tag" dist/*
