In Vim und Neovim gibt es keinen visuellen Editor; bearbeitet werden die Dateien der Fragmente selbst. Der Language Server `vdd-lsp` – derselbe wie in VS Code – liefert dazu Anzeigenamen hinter Links (Inlay Hints), Beschreibung des Ziels (Hover), Sprung zum Ziel und zu den Rückverweisen, Vervollständigung von Links und Meta-Daten, Diagnosen mit Schnellkorrekturen, Suche nach Fragmenten über Workspace-Symbole und DocDir-Links in Quellcode-Kommentaren. Strukturoperationen sind Befehle des Servers (`workspace/executeCommand`) und Code-Aktionen.

Installation: `vdd-lsp` liegt im Paket der Standalone-Anwendung neben `VisualDocDir.exe`, im Ordner `vim` die Beispielkonfigurationen. Unter Linux entsteht der Server mit `cargo build --release -p vdd-lsp`.

**Neovim (ab 0.10).** `vim/nvim/visualdocdir.lua` nach `~/.config/nvim/lua/` kopieren (Windows: `%LOCALAPPDATA%\nvim\lua\`) und in `init.lua` einbinden:

```lua
require('visualdocdir').setup({ cmd = { 'C:/Programme/VisualDocDir/vdd-lsp.exe' } })
```

Der Server startet für Dateien in Fragmenten (ein übergeordneter Ordner enthält `name.txt`) und für Quellcode unterhalb eines Ordners mit `flake.nix` oder `.git`. Weitere Optionen: `lang` (`de`/`en`), `code_filetypes`, `init_options` (etwa `additionalRoots`, `externalUrns`), `inlay_hints`, `link_picker` und `link_rel`.

**Vim mit coc.nvim.** Den Eintrag aus `vim/vim/coc-settings.json` in die eigene `coc-settings.json` übernehmen (`:CocConfig`, Pfad des Servers unter `command`) und `vim/vim/visualdocdir.vim` nach `~/.vim/plugin/` kopieren (Windows: `%USERPROFILE%\vimfiles\plugin\`). Geprüft ist die Neovim-Konfiguration (Neovim 0.12); die Vim-Variante ist ein Beispiel. Andere LSP-Clients für Vim bieten die Lesefunktionen ebenso; für die Strukturbefehle muss der Client Dateien anlegen, umbenennen und löschen können (`workspace/applyEdit` mit `resourceOperations`), sonst meldet der Server das.

**Strukturbefehle.** Sie wirken auf das Fragment der Datei, in der die Schreibmarke steht:

| Befehl | Wirkung |
|---|---|
| `:VddSection Titel` | neuer Abschnitt nach dem Fragment |
| `:VddSwapUp` / `:VddSwapDown` `[replace\|keep]` | ID mit der vorherigen/nächsten tauschen; ohne Argument zuerst die Vorschau (Links, Erwähnungen) |
| `:VddNew Typ [Titel]` | neues Fragment eines Fragmenttyps (`.vdd/types`, siehe „Konfigurationsordner und Fragmenttypen“) |
| `:VddSubsection Titel` | neuer Abschnitt als letztes Unterfragment |
| `:VddUp`, `:VddDown` | auf derselben Ebene verschieben |
| `:VddIndent`, `:VddOutdent` | ein- und ausrücken |
| `:VddSplit` | `text.md` ab der Zeile der Schreibmarke in ein neues Fragment teilen |
| `:VddMerge` | mit dem folgenden Fragment zusammenführen |
| `:VddDelete [remove\|break]` | löschen; zeigen Links darauf, entfernt `remove` sie (Linktext bleibt), `break` lässt sie unaufgelöst |
| `:VddWidenIds` | nummerierte IDs der Ebene um eine Stelle erweitern |
| `:VddLink` | DocDir-Link im Kommentar per Suche einfügen (siehe unten) |

Dieselben Operationen bis auf das Einfügen bietet die Liste der Code-Aktionen (Neovim: `vim.lsp.buf.code_action()`, coc: `<Plug>(coc-codeaction-cursor)`), jeweils nur, wo sie möglich sind. Der Server plant die Änderung wie in VS Code – neue UUIDs, angepasste Links, Lineage-Protokoll – und lässt sie vom Editor ausführen; die Neovim-Konfiguration speichert die geänderten Dateien gleich mit und öffnet danach das betroffene Fragment. Umbenennungen sind gewöhnliche Dateioperationen, Git erkennt sie beim nächsten `git add -A` als Umbenennung. Ein Rückgängig über mehrere Dateien gibt es hier nicht; dafür dient Git (`git restore`, `git stash`). Importierte Dokumente bleiben schreibgeschützt.

**Links im Quellcode suchen (Neovim).** Wer in einem Kommentar `dd:` tippt, bekommt eine Suche über alle Fragmente der Collection: Anzeigename und Pfad (etwa `VDDReq › Offline-Modus · VDDReq/40_Req/90_ENV/ENV-006!`) lassen sich mit beliebigen Wörtern durchsuchen. Die Auswahl ersetzt `dd:` durch `dd:urn:uuid:…?rel=implement`, danach geht es im Einfügemodus weiter; Abbrechen lässt `dd:` stehen. `:VddLink` macht dasselbe aus dem Normalmodus hinter der Schreibmarke. Die Suche läuft über `vim.ui.select` und ist damit die von Telescope (mit `telescope-ui-select`), fzf-lua oder snacks.nvim; ohne ein solches Plugin fragt Neovim erst nach Suchwörtern und zeigt dann die Treffer. Mit `link_picker = false` bleibt es bei der gewöhnlichen Vervollständigung, `link_rel` setzt eine andere Beziehung (`''` lässt `?rel=` weg).
