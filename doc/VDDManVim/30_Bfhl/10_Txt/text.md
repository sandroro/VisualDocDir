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
