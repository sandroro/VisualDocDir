#!/usr/bin/env bash
# Exports everything a DocDir build needs as a Nix binary cache (a plain
# directory) for machines with a native Nix installation in the air-gapped
# network (ENV-003). Runs in the Nix container, starting from the warm store.
#
#   tools/offline/export-store.sh          # creates .vdd/offline/nix-cache
#
# Environment: VOLUME (default vdd-nix), DOCS, STAGES, OUT as in make-image.sh.
#
# On the offline machine (copy the directory there, e.g. /srv/nix-cache):
#   nix copy --all --from file:///srv/nix-cache --no-check-sigs   # once, as a trusted Nix user
#   nix build .#legacyPackages.x86_64-linux.doc.<Doc>.html --offline \
#     --override-input docdir tarball+file:///srv/nix-cache/inputs/docdir.tar.gz \
#     --override-input docdir/nixpkgs tarball+file:///srv/nix-cache/inputs/nixpkgs.tar.gz
# See tools/offline/README.md.
set -euo pipefail

ROOT=$(git rev-parse --show-toplevel)
VOLUME=${VOLUME:-vdd-nix}
DOCS=${DOCS:-"VDDReq VDDMan VDDSchemaReq"}
STAGES=${STAGES:-"html html-one pdf full list log-annotations"}
OUT=${OUT:-$ROOT/.vdd/offline}
mkdir -p "$OUT/nix-cache"
# Docker on Windows needs Windows paths for bind mounts (Git Bash: /d/... -> D:/...).
HOST_OUT=$OUT
if command -v cygpath >/dev/null 2>&1; then HOST_OUT=$(cygpath -m "$OUT"); fi

SCRIPT='
set -eu
mkdir -p /work && tar -x -C /work
cd /work
F="--extra-experimental-features nix-command --extra-experimental-features flakes"
echo "== flake inputs (DocDir, nixpkgs)"
nix $F flake archive --to "file:///out/nix-cache?compression=zstd"
# Flake inputs as archives: Nix fetches locked GitHub inputs instead of
# substituting them; offline builds point to these files (--override-input).
mkdir -p /out/nix-cache/inputs
for i in docdir docdir.inputs.nixpkgs; do
  src=$(nix $F eval --raw --impure --expr "(builtins.getFlake \"path:/work\").inputs.$i.outPath")
  case "$i" in docdir) name=docdir ;; *) name=nixpkgs ;; esac
  tar -C /nix/store -czf "/out/nix-cache/inputs/$name.tar.gz" "$(basename "$src")"
done
for d in $DOCS; do
  for s in $STAGES; do
    echo "== building $d.$s (fills the store)"
    nix $F --option sandbox false build --no-link ".#legacyPackages.x86_64-linux.doc.$d.$s" 2>&1 | tail -1
  done
done
# The whole store: new documents need the complete toolchain including the
# bootstrap chain of the build tools, not only the closure of existing outputs.
echo "== exporting the Nix store ($(ls /nix/store | wc -l) entries)"
nix $F copy --all --to "file:///out/nix-cache?compression=zstd"
du -sh /out/nix-cache
'

git -C "$ROOT" archive --format=tar HEAD |
  MSYS_NO_PATHCONV=1 docker run -i --rm -v "$VOLUME:/nix" -v "$HOST_OUT:/out" -e DOCS="$DOCS" -e STAGES="$STAGES" nixos/nix sh -c "$SCRIPT"
echo "Binary cache: $OUT/nix-cache"
