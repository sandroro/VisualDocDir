#!/bin/sh
# Ready-to-use package of the standalone app (PLT-006):
#   dist/VisualDocDir-<version>-windows-x64/   VisualDocDir.exe, media/, templates/, LICENSE,
#     THIRD_PARTY_LICENSES.txt, LIESMICH.txt,
#     vdd-lsp.exe and vim/ (language server and configurations for Vim/Neovim, PLT-003),
#     vdd-firewall.ps1 (firewall rules for these programs only, ENV-008)
#   dist/VisualDocDir-<version>-windows-x64.zip
#
# Builds the editor bundle and the app with the Tauri window (needs MinGW-w64
# first in PATH, see crates/AGENT.md). Run from Git Bash in the repository root:
#   tools/app-package/package.sh
# With WINDOWS_CERT_PFX/WINDOWS_CERT_PASSWORD set (release workflow) the
# programs are signed (tools/release/sign.ps1, NFR-007).
# Nothing is downloaded at runtime; the app needs only the WebView2 runtime
# (part of Windows 10/11) and – for builds and imports – Docker or Nix.
#
# dd:urn:uuid:3ab2b1a6-e2a7-421a-97b0-f5e2bdc8b848?rel=implement
# dd:urn:uuid:4745bde1-6f9e-4248-9d46-a3791c3a2cc5?rel=implement
set -eu

root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
name="VisualDocDir-$version-windows-x64"
out="dist/$name"

mingw=${MINGW_BIN:-"$LOCALAPPDATA/Microsoft/WinGet/Packages/BrechtSanders.WinLibs.POSIX.MSVCRT_Microsoft.Winget.Source_8wekyb3d8bbwe/mingw64/bin"}
if [ -d "$mingw" ]; then PATH="$(cygpath -u "$mingw" 2>/dev/null || echo "$mingw"):$PATH"; fi
PATH="$HOME/.cargo/bin:$PATH"
export PATH

echo "== editor bundle"
(cd editors/web && npm run build --silent)
echo "== vdd-app $version (Tauri)"
cargo build --release -p vdd-app --features tauri
echo "== vdd-lsp $version"
cargo build --release -p vdd-lsp

echo "== $out"
if [ -e "$out" ]; then rm -r "$out"; fi
mkdir -p "$out/media" "$out/templates" "$out/vim"
cp target/release/vdd-app.exe "$out/VisualDocDir.exe"
# windows-gnu links the WebView2 loader dynamically; it belongs next to the exe.
cp target/release/WebView2Loader.dll "$out/"
cp editors/vscode/media/editor.js editors/vscode/media/source.js editors/vscode/media/editor.css "$out/media/"
cp -r templates/. "$out/templates/"
cp target/release/vdd-lsp.exe "$out/"
cp -r editors/vim/. "$out/vim/"
cp tools/firewall/vdd-firewall.ps1 "$out/"
cp LICENSE "$out/LICENSE"
cp THIRD_PARTY_LICENSES.txt "$out/"
if [ -n "${WINDOWS_CERT_PFX:-}" ]; then
  echo "== signing"
  pwsh -NoProfile -File tools/release/sign.ps1 "$out/VisualDocDir.exe" "$out/vdd-lsp.exe"
fi
cat > "$out/LIESMICH.txt" <<EOF
VisualDocDir $version – Standalone-Anwendung

Start: VisualDocDir.exe [Ordner]
  Ohne Ordner öffnet sich der zuletzt verwendete. Auf der Startseite lassen
  sich Collections und Dokumente anlegen, Ordner öffnen und Importe einrichten.

Voraussetzungen:
  - Windows 10/11 mit WebView2-Laufzeit (Teil von Windows)
  - für DocDir-Builds und Importe: Docker (z. B. Rancher Desktop) oder Nix
  - Git für Versionsstatus, Verlauf und Daten-Branches

Vim und Neovim: Language Server vdd-lsp.exe, Konfigurationen im Ordner vim
  (Neovim: vim/nvim/visualdocdir.lua, Vim mit coc.nvim: vim/vim/).

Offline-Modus: "offline": true in settings.json (oder VisualDocDir.exe --offline)
  Nichts verlässt den Rechner: keine Importe, keine Weblinks, Builds ohne Netz
  (Docker --network none --pull never, Nix --offline), Git nur lokal.
  Zusätzlich sperrt die Windows-Firewall auf Wunsch nur diese Programme
  (VisualDocDir.exe, vdd-lsp.exe) – andere Programme sind nicht betroffen:
    powershell -ExecutionPolicy Bypass -File vdd-firewall.ps1           (einrichten)
    powershell -ExecutionPolicy Bypass -File vdd-firewall.ps1 -Remove   (entfernen)
  Das Skript fragt nach Administratorrechten (UAC).

Einstellungen: %APPDATA%\\VisualDocDir\\settings.json
Zugangsdaten von Importen: nur im Secret-Store (Windows: DPAPI des Benutzers).

Lizenz: GPL-3.0-or-later (siehe LICENSE); Drittkomponenten: THIRD_PARTY_LICENSES.txt
EOF
# The CRLF of a Windows text file for Notepad users.
sed -i 's/$/\r/' "$out/LIESMICH.txt"

zip="dist/$name.zip"
if [ -e "$zip" ]; then rm "$zip"; fi
# Windows' own tar (bsdtar) writes zip archives.
(cd dist && /c/Windows/System32/tar.exe -a -c -f "$name.zip" "$name")
echo "== fertig: $zip"
