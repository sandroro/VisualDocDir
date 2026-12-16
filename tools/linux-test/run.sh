#!/bin/sh
# Linux check (PLT-005): builds and tests VisualDocDir in a Linux container
# (rust:1-alpine, musl) from the committed state (git clone, LF line
# endings), runs the Neovim test against the Linux language server and
# copies the static server to editors/vscode/server/vdd-lsp for the VSIX.
# Run from Git Bash in the repository root (Docker must be running):
#   tools/linux-test/run.sh
# Downloads the image, Alpine packages and crates on the first run; the cargo
# registry and build directory live in the volumes vdd-cargo and vdd-linux-target.
#
# dd:urn:uuid:c84d6610-3173-4558-9870-4b2f98cf5709?rel=implement
set -eu

root=$(cd "$(dirname "$0")/../.." && pwd)
w() { cygpath -m "$1" 2>/dev/null || echo "$1"; }
out="$root/editors/vscode/server"
mkdir -p "$out"

MSYS_NO_PATHCONV=1 docker run --rm \
  -v "$(w "$root"):/src:ro" \
  -v "$(w "$out"):/out" \
  -v vdd-cargo:/usr/local/cargo/registry \
  -v vdd-linux-target:/target \
  -e CARGO_TARGET_DIR=/target \
  rust:1-alpine sh -c '
set -e
apk add --no-cache git musl-dev neovim >/dev/null
git config --global --add safe.directory "*"
git config --global user.name test
git config --global user.email test@example.invalid
git clone -q /src /work
cd /work
# The DocDir submodule from the local checkout (no network needed for it).
commit=$(git ls-tree HEAD external/DocDir | awk "{print \$3}")
rmdir external/DocDir 2>/dev/null || true
git clone -q /src/external/DocDir external/DocDir
git -C external/DocDir checkout -q "$commit"
echo "== $(uname -sm), $(rustc --version), $(nvim --version | head -n 1)"
echo "== cargo test --workspace"
cargo test -q --workspace --no-fail-fast
echo "== cargo clippy"
rustup component add clippy >/dev/null 2>&1 || true
cargo clippy -q --workspace --all-targets -- -D warnings
echo "== vdd check doc"
cargo run -q -p vdd-cli -- check doc
echo "== vdd-lsp (release, static)"
cargo build -q --release -p vdd-lsp
cp /target/release/vdd-lsp /out/vdd-lsp
echo "== Neovim test (Linux)"
sh tools/vim-test/run.sh "$(command -v nvim)" /target/release/vdd-lsp
echo "== Linux-Test bestanden"
'
