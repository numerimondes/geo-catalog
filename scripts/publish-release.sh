#!/usr/bin/env bash
set +x
set -euo pipefail
# The short-lived GH_TOKEN is supplied by GitHub only to this step. Never emit
# authenticated API diagnostics: token masking is not a security boundary.
unset GH_DEBUG
export GH_PROMPT_DISABLED=1 NO_COLOR=1 CLICOLOR=0
tag=$1
[[ "$tag" =~ ^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]]
scripts/release-notes.sh "$tag" dist/manifest.json > release-notes.md
previous=$(git describe --tags --abbrev=0 "$tag^" 2>/dev/null || true)
if [[ -n "$previous" ]]; then
  if ! gh api --paginate "repos/$GH_REPO/compare/$previous...$tag?per_page=100" \
    --jq '.commits[] | .author.login // empty' > contributor-logins.txt 2>/dev/null; then
    printf '%s\n' 'GitHub contributor lookup failed; authenticated diagnostics suppressed.' >&2
    exit 1
  fi
  sort -u contributor-logins.txt | awk '/^[A-Za-z0-9][A-Za-z0-9-]*$/ && length($0)<=39' > contributors.txt
  if [[ -s contributors.txt ]]; then
    printf '\n## Contributors\n\n' >> release-notes.md
    sed 's/^/- @/' contributors.txt >> release-notes.md
  fi
fi
if ! gh release create "$tag" --verify-tag --notes-file release-notes.md --title "Geo Catalog $tag" dist/* >/dev/null 2>&1; then
  printf '%s\n' 'GitHub release publication failed; authenticated diagnostics suppressed.' >&2
  exit 1
fi
printf 'Published Geo Catalog %s.\n' "$tag"
