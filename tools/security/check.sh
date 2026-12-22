#!/usr/bin/env bash
# Security checks (NFR-008), run by .github/workflows/security.yml.
#   tools/security/check.sh [workflows] [secrets] [dependencies]   (default: all)
# The tools come from the nixpkgs of flake.lock; `dependencies` asks api.osv.dev.
set -euo pipefail
cd "$(dirname "$0")/../.."

tool() {
  local name=$1
  shift
  nix --extra-experimental-features "nix-command flakes" shell --inputs-from . "nixpkgs#$name" nixpkgs#shellcheck -c "$name" "$@"
}

[ $# -gt 0 ] || set -- workflows secrets dependencies
for check; do
  echo "== $check"
  case "$check" in
    # syntax, then security: pinned actions, token permissions, injections, caches
    workflows)
      tool actionlint
      tool zizmor --offline --persona=pedantic --no-progress .github
      ;;
    # credentials in all commits
    secrets) tool gitleaks git . --no-banner --redact ;;
    # Cargo.lock and package-lock.json; DocDir checks its own (external/DocDir)
    dependencies)
      tool osv-scanner scan source --config osv-scanner.toml \
        --lockfile Cargo.lock \
        --lockfile editors/web/package-lock.json \
        --lockfile editors/vscode/package-lock.json
      ;;
    *) echo "unknown check: $check" >&2; exit 2 ;;
  esac
done
