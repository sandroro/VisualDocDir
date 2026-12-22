#!/usr/bin/env bash
# Applies the branch rules of this directory (Git Flow, see CONTRIBUTING.md)
# to the repository: creates each ruleset or updates the one of the same
# name. Needs gh and admin rights.
#   .github/rulesets/apply.sh [owner/repository]
set -euo pipefail
repo=${1:-sandroro/VisualDocDir}
cd "$(dirname "$0")"
for f in *.json; do
  name=$(sed -n 's/^  "name": "\(.*\)",$/\1/p' "$f")
  id=$(gh api "repos/$repo/rulesets" --jq ".[] | select(.name == \"$name\") | .id")
  if [ -n "$id" ]; then
    gh api -X PUT "repos/$repo/rulesets/$id" --input "$f" --jq '"updated: \(.name)"'
  else
    gh api -X POST "repos/$repo/rulesets" --input "$f" --jq '"created: \(.name)"'
  fi
done
