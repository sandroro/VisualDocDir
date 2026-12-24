#!/bin/sh
# Builds VisualDocDir with Nix (flake.nix) into build/ of the repository:
#   tools/build.sh                 VSIX for VS Code (Windows and Linux server)
#   tools/build.sh vsix windows    also the standalone app for Windows (zip)
#   tools/build.sh linux           standalone app for Linux (needs the Nix store)
#   tools/build.sh VDDReq-pdf      any other package of the flake
# Result: build/<target>/, real files instead of the `result` link of
# `nix build`, which Windows cannot open. Replaces an earlier build/<target>.
#
# Uses the local Nix, else Docker (image nixos/nix, store in the volume
# vdd-nix: only the first run downloads the toolchain). On Windows run it
# from Git Bash. Builds what git knows: `git add` new files first.
#
# dd:urn:uuid:ac30197f-123a-4525-a513-a2a6dff091ea?rel=implement
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
[ $# -gt 0 ] || set -- vsix
for target in "$@"; do
  case $target in
    *[!A-Za-z0-9_-]* | -*) echo "invalid target: $target" >&2; exit 2 ;;
  esac
done
mkdir -p "$root/build"

# Runs with $src (repository), $out (build/), $options (of nix build) and the
# targets as arguments.
build='
set -eu
for target in "$@"; do
  case $target in
    windows) attr=visualdocdir-windows ;;
    linux) attr=visualdocdir ;;
    *) attr=$target ;;
  esac
  echo "== $target (nix build .#$attr)"
  path=$(nix --extra-experimental-features "nix-command flakes" build "git+file://$src#$attr" \
    --no-write-lock-file --no-link --print-out-paths --print-build-logs ${options:-})
  if [ -e "$out/$target" ]; then chmod -R u+w "$out/$target"; rm -r "$out/$target"; fi
  if [ -d "$path" ]; then cp -rL "$path" "$out/$target"; else mkdir "$out/$target"; cp -L "$path" "$out/$target/"; fi
  chmod -R u+w "$out/$target"
done
'

if command -v nix >/dev/null 2>&1; then
  src=$root out=$root/build sh -c "$build" sh "$@"
else
  docker info >/dev/null 2>&1 || { echo "Neither Nix nor a running Docker found (Rancher Desktop started?)." >&2; exit 1; }
  w() { cygpath -m "$1" 2>/dev/null || echo "$1"; }
  # The repository belongs to another user than root in the container.
  MSYS_NO_PATHCONV=1 docker run --rm \
    -v "$(w "$root"):/src:ro" \
    -v "$(w "$root/build"):/out" \
    -v vdd-nix:/nix \
    -e src=/src -e out=/out -e options='--option sandbox false' \
    nixos/nix sh -c 'git config --global --add safe.directory "*"
'"$build"'
chown -R "$(stat -c %u:%g /out)" /out 2>/dev/null || true' sh "$@"
fi

echo "== done"
for target in "$@"; do echo "build/$target:"; ls "$root/build/$target"; done
case " $* " in
  *" vsix "*) echo "Install: code --install-extension $(cd "$root" && ls build/vsix/*.vsix) --force, then reload the VS Code window" ;;
esac
