#!/usr/bin/env bash
# Creates a Docker image with Nix, DocDir and every dependency of the DocDir
# pipeline, for builds without network access (ENV-002), and saves it as a
# file for `docker load`.
#
#   tools/offline/make-image.sh            # needs network once (or a warm volume)
#
# Environment:
#   IMAGE   image name                     (default: visualdocdir/docdir-nix)
#   TAG     image tag                      (default: DocDir commit, 12 chars)
#   VOLUME  Nix store volume to start from (default: vdd-nix; empty: none)
#   DOCS    documents whose outputs are built to fill the store
#   STAGES  DocDir stages built for each document
#   OUT     output directory for the image file (default: .vdd/offline)
#
# In the air-gapped network:
#   docker load -i visualdocdir-docdir-nix-<tag>.tar.gz
#   VS Code settings: visualdocdir.build.dockerImage = visualdocdir/docdir-nix:<tag>
#                     visualdocdir.build.offline     = true
set -euo pipefail

ROOT=$(git rev-parse --show-toplevel)
COMMIT=$(grep -o 'DocDir/[0-9a-f]\{40\}' "$ROOT/flake.nix" | head -1 | cut -d/ -f2)
IMAGE=${IMAGE:-visualdocdir/docdir-nix}
TAG=${TAG:-${COMMIT:0:12}}
VOLUME=${VOLUME-vdd-nix}
DOCS=${DOCS:-"VDDReq VDDMan VDDSchemaReq"}
STAGES=${STAGES:-"html html-one pdf full list log-annotations"}
OUT=${OUT:-$ROOT/.vdd/offline}
NAME=vdd-offline-image-$$

mkdir -p "$OUT"
MOUNT=()
if [ -n "$VOLUME" ] && docker volume inspect "$VOLUME" >/dev/null 2>&1; then
  echo "== starting from the Nix store in volume $VOLUME"
  MOUNT=(-v "$VOLUME:/cache:ro")
fi

# The committed state of the repository (LF, correct file modes) as build input.
SCRIPT='
set -eu
if [ -d /cache/store ]; then
  echo "== copying the warm Nix store"
  # Paths of the base image are identical and partly in use: do not overwrite
  # them; the database of the volume knows all paths and replaces the image one.
  cp -an /cache/store/. /nix/store/
  cp -a /cache/var/. /nix/var/
fi
mkdir -p /work && tar -x -C /work
cd /work
echo "== archiving flake inputs (DocDir, nixpkgs)"
nix --extra-experimental-features "nix-command flakes" flake archive
for d in $DOCS; do
  for s in $STAGES; do
    echo "== building $d.$s"
    nix --extra-experimental-features "nix-command flakes" --option sandbox false build --no-link -L ".#legacyPackages.x86_64-linux.doc.$d.$s" 2>&1 | tail -3
  done
done
echo "== store size: $(du -sh /nix/store | cut -f1)"
'

# MSYS_NO_PATHCONV: keep container paths as they are under Git Bash on Windows.
git -C "$ROOT" archive --format=tar HEAD |
  MSYS_NO_PATHCONV=1 docker run -i --name "$NAME" "${MOUNT[@]}" -e DOCS="$DOCS" -e STAGES="$STAGES" nixos/nix sh -c "$SCRIPT"

echo "== committing $IMAGE:$TAG"
docker commit \
  --change 'LABEL org.opencontainers.image.title="VisualDocDir DocDir build image"' \
  --change "LABEL org.visualdocdir.docdir-commit=$COMMIT" \
  "$NAME" "$IMAGE:$TAG" >/dev/null
docker rm "$NAME" >/dev/null

FILE="$OUT/$(echo "$IMAGE" | tr '/' '-')-$TAG.tar.gz"
echo "== saving $FILE"
docker save "$IMAGE:$TAG" | gzip -1 > "$FILE"
ls -lh "$FILE"
echo "Import offline with: docker load -i $(basename "$FILE")"
