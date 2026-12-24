Jede Version steht unter **GitHub Releases** des Projekts zum Download bereit:

| Datei | Inhalt |
| --- | --- |
| `VisualDocDir-<Version>-windows-x64.zip` | Anwendung für Windows, mit Language Server und Vim-/Neovim-Konfigurationen |
| `VisualDocDir-<Version>-linux-x64.tar.gz` | Anwendung für Linux (x86_64, WebKitGTK 4.1), mit Language Server, `vdd` und Vim-/Neovim-Konfigurationen |
| `THIRD_PARTY_LICENSES.txt` | Lizenzen der mitgelieferten Fremdkomponenten |
| `SHA256SUMS.txt` | SHA-256-Prüfsummen aller Dateien |

**Windows.** Das fertige Paket `VisualDocDir-<Version>-windows-x64.zip` entpacken und `VisualDocDir.exe` starten. Neben dem Programm liegen `WebView2Loader.dll`, der Ordner `media` (Editor) und `templates` (Vorlagen); im Quellbaum findet die Anwendung beides unter `editors/vscode`. Das Paket entsteht mit `tools/app-package/package.sh`; ohne Installation von Rust, Node.js und MinGW baut es `nix build .#visualdocdir-windows` im Quellbaum nach `result` (unsigniert), unter Windows über Docker. Zur Laufzeit wird nichts heruntergeladen; nötig sind nur die WebView2-Laufzeit (Teil von Windows 10/11) und für Build und Importe Docker oder Nix.

**Linux.** Jedes Release enthält `VisualDocDir-<Version>-linux-x64.tar.gz`, aufgebaut wie ein Installationspräfix (`bin/`, `share/`): `tar -xzf VisualDocDir-<Version>-linux-x64.tar.gz -C ~/.local --strip-components=1` installiert es für den eigenen Benutzer, danach startet `visualdocdir <Ordner>` oder der Desktop-Eintrag die Anwendung. Sie benötigt WebKitGTK 4.1 (Debian/Ubuntu: `libwebkit2gtk-4.1-0`, Fedora: `webkit2gtk4.1`) und läuft auf Distributionen mit glibc 2.35 oder neuer. Alternativ baut Nix die Anwendung aus dem Quellbaum: `nix build .#visualdocdir` (im Repository) erzeugt `result/bin/visualdocdir` mit eigenem Programmfenster (Tauri mit WebKitGTK), dazu den Language Server `vdd-lsp`, das Kommandozeilenwerkzeug `vdd`, Editor, Vorlagen, die Vim-/Neovim-Konfigurationen (`share/visualdocdir/vim`) und einen Desktop-Eintrag. `nix run . -- <Ordner>` startet sie direkt; dauerhaft installieren lässt sie sich mit `nix profile install .#visualdocdir` oder in einer NixOS- bzw. Home-Manager-Konfiguration über das Flake des Repositorys und dessen Modul `modules.nixos.visualdocdir` bzw. `modules.homeManager.visualdocdir`. `nix build .#visualdocdir-browser` baut die Variante ohne Tauri, die den Editor in Chromium oder Edge öffnet. Abhängigkeiten kommen nur aus den Lock-Dateien des Quellbaums (Cargo, npm, Nix).

**macOS.** Ein fertiges Paket gibt es nicht; gebaut wird aus dem Quellbaum. macOS ist nicht getestet.
