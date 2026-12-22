#!/usr/bin/env bash
# Standalone package for Linux (PLT-008, NFR-007) as tar.gz – the same
# contents as the Nix package (tools/nix/modules/visualdocdir.nix), laid out
# like an installation prefix:
#
#   dist/VisualDocDir-<version>-linux-x64/
#     bin/visualdocdir        launcher (sets WebKitGTK defaults, starts vdd-app)
#     bin/vdd-app, vdd-lsp, vdd
#     share/visualdocdir/{media,templates,vim}
#     share/applications/visualdocdir.desktop, share/icons/…/visualdocdir.png
#     share/doc/visualdocdir/{LICENSE,THIRD_PARTY_LICENSES.txt,README.md}
#   dist/VisualDocDir-<version>-linux-x64.tar.gz
#
# Install: tar -xzf <archive> -C ~/.local --strip-components=1
#
# Needs Rust, Node.js (editor bundle, `npm ci` done) and the WebKitGTK 4.1
# development files (Debian/Ubuntu: libwebkit2gtk-4.1-dev). VDD_LSP may name
# a prebuilt language server (the release uses the static musl build).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
name="VisualDocDir-$version-linux-x64"
out="dist/$name"
rm -rf "$out" "dist/$name.tar.gz"
mkdir -p "$out/bin" "$out/share/visualdocdir/media"

echo "== editor bundle"
(cd editors/web && npm run build)

echo "== vdd-app $version (Tauri, WebKitGTK) and vdd"
cargo build --release --locked -p vdd-app -p vdd-cli --features vdd-app/tauri
lsp=${VDD_LSP:-}
if [ -z "$lsp" ]; then
  echo "== vdd-lsp $version"
  cargo build --release --locked -p vdd-lsp
  lsp=target/release/vdd-lsp
fi

install -m755 target/release/vdd-app target/release/vdd "$out/bin/"
install -m755 "$lsp" "$out/bin/vdd-lsp"
cat > "$out/bin/visualdocdir" <<'EOF'
#!/bin/sh
# VisualDocDir standalone app. DMA-BUF rendering of WebKitGTK shows blank
# windows on some GPU drivers; set WEBKIT_DISABLE_DMABUF_RENDERER=0 to use it.
: "${WEBKIT_DISABLE_DMABUF_RENDERER:=1}"
export WEBKIT_DISABLE_DMABUF_RENDERER
exec "$(dirname "$(readlink -f "$0")")/vdd-app" "$@"
EOF
chmod 755 "$out/bin/visualdocdir"

share="$out/share/visualdocdir"
install -m644 editors/vscode/media/editor.js editors/vscode/media/source.js editors/vscode/media/editor.css "$share/media/"
cp -r templates "$share/templates"
cp -r editors/vim "$share/vim"
install -Dm644 crates/vdd-app/icons/icon.png "$out/share/icons/hicolor/256x256/apps/visualdocdir.png"
mkdir -p "$out/share/applications"
cat > "$out/share/applications/visualdocdir.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=VisualDocDir
GenericName=DocDir-Editor
Comment=Visueller Editor für DocDir-Dokumente
Exec=visualdocdir %f
Icon=visualdocdir
Categories=Office;Development;
MimeType=inode/directory;
EOF
mkdir -p "$out/share/doc/visualdocdir"
install -m644 LICENSE THIRD_PARTY_LICENSES.txt "$out/share/doc/visualdocdir/"
cat > "$out/share/doc/visualdocdir/README.md" <<EOF
# VisualDocDir $version – Standalone-Anwendung für Linux

Installieren (Präfix ~/.local, \`~/.local/bin\` im PATH):

    tar -xzf $name.tar.gz -C ~/.local --strip-components=1

Starten: \`visualdocdir <Ordner>\` oder über den Desktop-Eintrag.
Benötigt WebKitGTK 4.1 (Debian/Ubuntu: libwebkit2gtk-4.1-0, Fedora: webkit2gtk4.1).
Mit \`visualdocdir <Ordner> --no-window\` läuft nur der lokale Server; die Adresse lässt sich in einem Browser öffnen.

Lizenz: GPL-3.0-or-later (LICENSE); Fremdkomponenten: THIRD_PARTY_LICENSES.txt.
EOF

echo "== $name.tar.gz"
tar -C dist --owner=0 --group=0 -czf "dist/$name.tar.gz" "$name"
ls -l "dist/$name.tar.gz"
