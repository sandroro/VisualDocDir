Der Language Server `vdd-lsp` liegt im Paket der Standalone-Anwendung neben dem Programm, im Ordner `vim` die Beispielkonfigurationen. Einzeln steht er unter **GitHub Releases** als `vdd-lsp-<Version>-windows-x64.exe` und `vdd-lsp-<Version>-linux-x64`; aus dem Quellbaum entsteht er mit `cargo build --release -p vdd-lsp`. Server und Konfigurationen laufen unter Windows und Linux; macOS ist nicht getestet.

**Neovim (ab 0.10).** `vim/nvim/visualdocdir.lua` nach `~/.config/nvim/lua/` kopieren (Windows: `%LOCALAPPDATA%\nvim\lua\`) und in `init.lua` einbinden:

```lua
require('visualdocdir').setup({ cmd = { 'C:/Programme/VisualDocDir/vdd-lsp.exe' } })
```

Der Server startet für Dateien in Fragmenten (ein übergeordneter Ordner enthält `name.txt`) und für Quellcode unterhalb eines Ordners mit `flake.nix` oder `.git`. Weitere Optionen: `lang` (`de`/`en`), `code_filetypes`, `init_options` (etwa `additionalRoots`, `externalUrns` oder `docdir = { docdir = '/pfad/zu/DocDir' }`, wenn nicht mit dem DocDir der `flake.lock` gebaut wird), `inlay_hints`, `link_picker` und `link_rel`.

**Vim mit coc.nvim.** Den Eintrag aus `vim/vim/coc-settings.json` in die eigene `coc-settings.json` übernehmen (`:CocConfig`, Pfad des Servers unter `command`) und `vim/vim/visualdocdir.vim` nach `~/.vim/plugin/` kopieren (Windows: `%USERPROFILE%\vimfiles\plugin\`). Geprüft ist die Neovim-Konfiguration (Neovim 0.12); die Vim-Variante ist ein Beispiel. Andere LSP-Clients für Vim bieten die Lesefunktionen ebenso; für die Strukturbefehle muss der Client Dateien anlegen, umbenennen und löschen können (`workspace/applyEdit` mit `resourceOperations`), sonst meldet der Server das.

**Persönliche Konfigurationsordner** mit `templates/` und `types/` nennt in Neovim `init_options = { configDirs = { … } }`.
