<!-- Generated from the DocDir document doc/VDDManVim by `vdd export-md` – edit the document, not this file. -->

# VisualDocDir für Vim und Neovim

In Vim und Neovim gibt es keinen visuellen Editor; bearbeitet werden die Dateien der Fragmente selbst. Der Language Server `vdd-lsp` – derselbe wie in VS Code – liefert dazu Anzeigenamen hinter Links (Inlay Hints), Beschreibung des Ziels (Hover), Sprung zum Ziel und zu den Rückverweisen, Vervollständigung von Links und Meta-Daten, Diagnosen mit Schnellkorrekturen, Suche nach Fragmenten über Workspace-Symbole und DocDir-Links in Quellcode-Kommentaren. Strukturoperationen sind Befehle des Servers (`workspace/executeCommand`) und Code-Aktionen.

Die Begriffe – Fragment, Relation, Fragmenttyp, Prüfungen – erklärt das Handbuch `VDDMan` (die `README.md` der VS-Code-Extension).

> Dieses Handbuch ist ein DocDir-Dokument (`doc/VDDManVim`); die `README.md` in `editors/vim` wird daraus mit `vdd export-md` erzeugt.

## Installation

Der Language Server `vdd-lsp` liegt im Paket der Standalone-Anwendung neben dem Programm, im Ordner `vim` die Beispielkonfigurationen. Einzeln steht er unter **GitHub Releases** als `vdd-lsp-<Version>-windows-x64.exe` und `vdd-lsp-<Version>-linux-x64`; aus dem Quellbaum entsteht er mit `cargo build --release -p vdd-lsp`. Server und Konfigurationen laufen unter Windows und Linux; macOS ist nicht getestet.

**Neovim (ab 0.10).** `vim/nvim/visualdocdir.lua` nach `~/.config/nvim/lua/` kopieren (Windows: `%LOCALAPPDATA%\nvim\lua\`) und in `init.lua` einbinden:

```lua
require('visualdocdir').setup({ cmd = { 'C:/Programme/VisualDocDir/vdd-lsp.exe' } })
```

Der Server startet für Dateien in Fragmenten (ein übergeordneter Ordner enthält `name.txt`) und für Quellcode unterhalb eines Ordners mit `flake.nix` oder `.git`. Weitere Optionen: `lang` (`de`/`en`), `code_filetypes`, `init_options` (etwa `additionalRoots`, `externalUrns` oder `docdir = { docdir = '/pfad/zu/DocDir' }`, wenn nicht mit dem DocDir der `flake.lock` gebaut wird), `inlay_hints`, `link_picker` und `link_rel`.

**Vim mit coc.nvim.** Den Eintrag aus `vim/vim/coc-settings.json` in die eigene `coc-settings.json` übernehmen (`:CocConfig`, Pfad des Servers unter `command`) und `vim/vim/visualdocdir.vim` nach `~/.vim/plugin/` kopieren (Windows: `%USERPROFILE%\vimfiles\plugin\`). Geprüft ist die Neovim-Konfiguration (Neovim 0.12); die Vim-Variante ist ein Beispiel. Andere LSP-Clients für Vim bieten die Lesefunktionen ebenso; für die Strukturbefehle muss der Client Dateien anlegen, umbenennen und löschen können (`workspace/applyEdit` mit `resourceOperations`), sonst meldet der Server das.

**Persönliche Konfigurationsordner** mit `templates/` und `types/` nennt in Neovim `init_options = { configDirs = { … } }`.

## Strukturbefehle

Sie wirken auf das Fragment der Datei, in der die Schreibmarke steht:

| Befehl | Wirkung |
|---|---|
| `:VddSection Titel` | neuer Abschnitt nach dem Fragment |
| `:VddSwapUp` / `:VddSwapDown` `[replace\|keep]` | ID mit der vorherigen/nächsten tauschen; ohne Argument zuerst die Vorschau (Links, Erwähnungen) |
| `:VddNew Typ [Titel]` | neues Fragment eines Fragmenttyps (`.vdd/types`, siehe Handbuch `VDDMan`) |
| `:VddSubsection Titel` | neuer Abschnitt als letztes Unterfragment |
| `:VddUp`, `:VddDown` | auf derselben Ebene verschieben |
| `:VddIndent`, `:VddOutdent` | ein- und ausrücken |
| `:VddSplit` | `text.md` ab der Zeile der Schreibmarke in ein neues Fragment teilen |
| `:VddMerge` | mit dem folgenden Fragment zusammenführen |
| `:VddDelete [remove\|break]` | löschen; zeigen Links darauf, entfernt `remove` sie (Linktext bleibt), `break` lässt sie unaufgelöst |
| `:VddWidenIds` | nummerierte IDs der Ebene um eine Stelle erweitern |
| `:VddLink` | DocDir-Link im Kommentar per Suche einfügen (siehe „Links im Quellcode“) |

Dieselben Operationen bis auf das Einfügen bietet die Liste der Code-Aktionen (Neovim: `vim.lsp.buf.code_action()`, coc: `<Plug>(coc-codeaction-cursor)`), jeweils nur, wo sie möglich sind. Der Server plant die Änderung wie in VS Code – neue UUIDs, angepasste Links, Lineage-Protokoll – und lässt sie vom Editor ausführen; die Neovim-Konfiguration speichert die geänderten Dateien gleich mit und öffnet danach das betroffene Fragment. Umbenennungen sind gewöhnliche Dateioperationen, Git erkennt sie beim nächsten `git add -A` als Umbenennung. Ein Rückgängig über mehrere Dateien gibt es hier nicht; dafür dient Git (`git restore`, `git stash`). Importierte Dokumente bleiben schreibgeschützt.

`:VddNew Typ [Titel]` legt das Fragment nach dem aktuellen an (z. B. `:VddNew Anforderung Neustart`); Typen ohne Überschrift bietet die Code-Aktion „Neu nach …“ an. `:VddSwapUp`/`:VddSwapDown` zeigen die Vorschau, mit `replace` (Erwähnungen mitändern) oder `keep` wird getauscht. Kommt ein neues Fragment hinter den größten zweistelligen Präfix (`90_…`), nutzt der Server ohne Rückfrage den freien Platz (`95_…`).

## Links im Quellcode

In Neovim: Wer in einem Kommentar `dd:` tippt, bekommt eine Suche über alle Fragmente der Collection: Anzeigename und Pfad (etwa `VDDReq › Offline-Modus · VDDReq/40_Req/90_ENV/ENV-006!`) lassen sich mit beliebigen Wörtern durchsuchen. Die Auswahl ersetzt `dd:` durch `dd:urn:uuid:…?rel=implement`, danach geht es im Einfügemodus weiter; Abbrechen lässt `dd:` stehen. `:VddLink` macht dasselbe aus dem Normalmodus hinter der Schreibmarke. Die Suche läuft über `vim.ui.select` und ist damit die von Telescope (mit `telescope-ui-select`), fzf-lua oder snacks.nvim; ohne ein solches Plugin fragt Neovim erst nach Suchwörtern und zeigt dann die Treffer. Mit `link_picker = false` bleibt es bei der gewöhnlichen Vervollständigung, `link_rel` setzt eine andere Beziehung (`''` lässt `?rel=` weg).

## Offline-Betrieb

Der Language Server arbeitet immer offline und trennt sich unter Linux zusätzlich selbst vom Netz (eigener Netzwerk-Namespace). Vim und Neovim behalten ihr Netz. Ist die Isolation nicht verfügbar, meldet der Server das in seiner Fehlerausgabe.

## Bekannte Einschränkungen

- Es gibt keinen visuellen Editor und kein Rückgängig über mehrere Dateien (dafür Git).
- Einfügen von Bildern, Tabellen und Diagrammen, Vorlagen, Build und Importe sind nicht als Befehle verfügbar.
