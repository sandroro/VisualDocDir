#!/bin/sh
# End-to-end test of the Neovim configuration (PLT-003): creates a scratch
# collection (git repo, three sections, one link), starts headless Neovim with
# editors/vim/nvim/visualdocdir.lua and runs every :Vdd… command against it.
# Run from Git Bash in the repository root:
#   tools/vim-test/run.sh [path/to/nvim] [path/to/vdd-lsp]
#
# dd:urn:uuid:4745bde1-6f9e-4248-9d46-a3791c3a2cc5?rel=implement
set -eu

root=$(cd "$(dirname "$0")/../.." && pwd)
nvim=${1:-"/c/Program Files/Neovim/bin/nvim.exe"}
server=${2:-"$root/target/debug/vdd-lsp.exe"}
if [ ! -x "$server" ]; then
  PATH="$HOME/.cargo/bin:$PATH" cargo build -q -p vdd-lsp
fi

dir=$(mktemp -d)
trap 'rm -r "$dir"' EXIT
coll="$dir/coll"
mkdir -p "$coll/Doc"
printf '{\n  # vdd:documents:begin\n  # vdd:documents:end\n}\n' > "$coll/flake.nix"
printf 'urn:uuid:0d3a6c1e-0000-4a8e-9a0b-000000000000\n' > "$coll/Doc/name.txt"
printf 'article\n' > "$coll/Doc/type.txt"
printf '# Dokument\n' > "$coll/Doc/text.md"
for n in 1 2 3; do
  case $n in 1) d=10_A ;; 2) d=20_B ;; 3) d=30_C ;; esac
  mkdir "$coll/Doc/$d"
  printf 'urn:uuid:0d3a6c1e-%s%s%s%s-4a8e-9a0b-00000000000%s\n' $n $n $n $n $n > "$coll/Doc/$d/name.txt"
done
printf '# Alpha\n\nErster Absatz.\n\nZweiter Absatz.\n' > "$coll/Doc/10_A/text.md"
printf '# Beta\n' > "$coll/Doc/20_B/text.md"
printf '# Gamma\n\nSiehe [Beta](dd:urn:uuid:0d3a6c1e-2222-4a8e-9a0b-000000000002).\n' > "$coll/Doc/30_C/text.md"
mkdir -p "$coll/.vdd/types/Notiz"
printf '{"name": "Notiz", "kind": "text", "ask": ["shortText"]}\n' > "$coll/.vdd/types/Notiz/type.json"
printf 'type: note\n' > "$coll/.vdd/types/Notiz/meta.yaml"
printf 'Hinweis: …\n' > "$coll/.vdd/types/Notiz/text.md"
(cd "$coll" && git init -q . && git -c core.autocrlf=false add -A && git -c user.name=t -c user.email=t@t commit -qm init)

w() { cygpath -m "$1" 2>/dev/null || echo "$1"; }
"$nvim" --headless --clean -l "$(w "$root/tools/vim-test/nvimtest.lua")" "$(w "$root")" "$(w "$coll")" "$(w "$server")"
if grep -rl "$(printf '\r')" "$coll/Doc"; then echo "FAIL: CRLF in the files above"; exit 1; fi
echo "== Neovim-Test bestanden"
