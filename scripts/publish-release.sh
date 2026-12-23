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
  # Compare only the commits included in this release. GitHub displays avatars
  # from plain @mentions, without a repeated Contributors heading.
  if ! gh api --paginate "repos/$GH_REPO/compare/$previous...$tag?per_page=100" \
    --jq '.commits[] | [.sha, (.author.login // "")] | @tsv' > compared-commits.tsv 2>/dev/null; then
    printf '%s\n' 'GitHub contributor lookup failed; authenticated diagnostics suppressed.' >&2
    exit 1
  fi
  cut -f1 compared-commits.tsv > commit-shas.txt
  cut -f2 compared-commits.tsv > contributor-logins.txt
  # Only include merged PRs whose merge commit belongs to the exact release range.
  if ! gh api --paginate "repos/$GH_REPO/pulls?state=closed&per_page=100" \
    --jq '.[] | select(.merged_at != null) | {sha:.merge_commit_sha, number, author:.user.login, title}' > merged-prs.jsonl 2>/dev/null; then
    printf '%s\n' 'GitHub pull request lookup failed; authenticated diagnostics suppressed.' >&2
    exit 1
  fi
  jq -c --rawfile commits commit-shas.txt '($commits | split("\n")) as $ids | select(.sha as $sha | $ids | index($sha))' merged-prs.jsonl > release-prs.jsonl
  jq -r '.author // empty' release-prs.jsonl >> contributor-logins.txt
  sort -u contributor-logins.txt | awk '/^[A-Za-z0-9][A-Za-z0-9-]*$/ && length($0)<=39' > contributors.txt
  if [[ -s contributors.txt ]]; then
    printf '\n' >> release-notes.md
    sed 's/^/@/' contributors.txt | paste -sd ' ' - >> release-notes.md
  fi
  if [[ -s release-prs.jsonl ]]; then
    printf '\n## Merged pull requests\n\n' >> release-notes.md
    jq -rs 'unique_by(.number)[] | "- #\(.number): \(.title | gsub("[\\r\\n]"; " ") | gsub("[<>&]"; " ")) (@\(.author))"' release-prs.jsonl >> release-notes.md
  fi
fi
if ! gh release create "$tag" --verify-tag --notes-file release-notes.md --title "Geo Catalog $tag" dist/* docs-release/index.html docs-release/index.html.sha256 >/dev/null 2>&1; then
  printf '%s\n' 'GitHub release publication failed; authenticated diagnostics suppressed.' >&2
  exit 1
fi
printf 'Published Geo Catalog %s.\n' "$tag"
