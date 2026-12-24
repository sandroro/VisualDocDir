#!/bin/sh
# Nix for the repository without a Nix installation (PLT-010): runs the nix
# command in Docker (image nixos/nix, store in the volume vdd-nix, so only
# the first run downloads the toolchain). With Nix installed it just calls it.
#
#   Windows cmd   nix build            (nix.cmd in the repository root)
#   PowerShell    .\nix build .#vsix
#   Git Bash      tools/nix/nix.sh build .#docs
#
# `build` puts real files into result/ (several packages: result-1/ …):
# Windows cannot open the links into the Nix store that Nix itself makes.
# Another place: --out-link result-<name>. VDD_NIX_IMAGE: another image with Nix.
#
# dd:urn:uuid:ac30197f-123a-4525-a513-a2a6dff091ea?rel=implement
set -eu
cd "$(dirname "$0")/../.."

if command -v nix >/dev/null 2>&1; then exec nix --extra-experimental-features 'nix-command flakes' "$@"; fi
docker info >/dev/null 2>&1 || { echo "Neither Nix nor a running Docker found (Rancher Desktop started?)." >&2; exit 1; }

out=
if [ "${1:-}" = build ]; then
  out=result
  # Take the options for the link out of the arguments.
  n=$#
  while [ "$n" -gt 0 ]; do
    a=$1; shift; n=$((n - 1))
    case $a in
      -o | --out-link)
        [ "$n" -gt 0 ] || { echo "$a needs a name" >&2; exit 2; }
        out=$1; shift; n=$((n - 1)) ;;
      --no-link) out=; set -- "$@" "$a" ;;
      *) set -- "$@" "$a" ;;
    esac
  done
  # Replaced on every build: only names that .gitignore reserves for results.
  case $out in
    '' | result) ;;
    *[!A-Za-z0-9_-]*) echo "--out-link: only names like result-<name>" >&2; exit 2 ;;
    result-?*) ;;
    *) echo "--out-link: only names like result-<name>" >&2; exit 2 ;;
  esac
fi

root=$(cygpath -m "$PWD" 2>/dev/null || pwd)
# The repository belongs to another user than root in the container.
# shellcheck disable=SC2016 # expanded in the container
MSYS_NO_PATHCONV=1 docker run --rm -i --init \
  -v "$root:/src" -v vdd-nix:/nix -w /src -e "out=$out" \
  "${VDD_NIX_IMAGE:-nixos/nix}" sh -c '
set -eu
git config --global --add safe.directory "*"
nix() { command nix --extra-experimental-features "nix-command flakes" --option sandbox false "$@"; }
if [ -z "$out" ]; then nix "$@"; exit; fi
mkdir /tmp/links
nix "$@" --out-link "/tmp/links/$out"
for link in /tmp/links/*; do
  to=/src/${link##*/}
  if [ -L "$to" ]; then rm "$to"; elif [ -e "$to" ]; then chmod -R u+w "$to"; rm -r "$to"; fi
  cp -rL "$link" "$to"
  chmod -R u+w "$to"
  chown -R "$(stat -c %u:%g /src)" "$to" 2>/dev/null || true
  echo "== ${to#/src/}"
  ls "$to"
done
' sh "$@"
