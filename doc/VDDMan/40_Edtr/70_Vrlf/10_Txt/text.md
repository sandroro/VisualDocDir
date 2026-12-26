Neue und geänderte Elemente sind am Rand und in der Gliederung farbig markiert (Stand gegenüber dem letzten Commit).
**⋯ → Verlauf…** zeigt die Commits und die Abstammung eines Elements; „vergleichen“ stellt einen Commit dem Arbeitsstand gegenüber. **⋯ → Änderungen seit letztem Commit…** zeigt die geänderten Zeilen.

**Zwei Stände vergleichen (Kommandozeile):** `vdd diff` listet, welche Elemente zwischen zwei Git-Ständen neu (`+`), gelöscht (`−`), geändert (`±`) oder nur verschoben oder umbenannt (`↷`) sind, z. B. für ein Review oder die Änderungsübersicht einer Lieferung:

| Aufruf | verglichen wird |
| --- | --- |
| `vdd diff v26.1.1 doc` | Tag, Branch oder Commit bis Arbeitsstand, auch noch nicht Committetes |
| `vdd diff a1b2c3d..e4f5a6b doc` | Commit bis Commit |
| `vdd diff main...HEAD doc` | nur die Änderungen seit der gemeinsamen Basis |
| `vdd diff --since 01.12.2026 doc` | seit Beginn des Tages bis Arbeitsstand |
| `vdd diff --since 01.12.2026 --until 15.12.2026 doc` | von Beginn des ersten bis Ende des letzten Tages |

Statt `doc` geht auch der Ordner eines Dokuments oder eines Abschnitts. Elemente werden über ihre URN zugeordnet: Umbenannte und verschobene Elemente erscheinen nicht als gelöscht und neu, ein neues Sortierpräfix allein ist keine Änderung. Zwischen Dokumenten verschobene Elemente erkennt der Vergleich, wenn beide Dokumente angegeben sind. Ein Datum bedeutet den letzten Commit des aktuellen Branches vor Beginn bzw. bis Ende des Tages; die erste Zeile der Ausgabe nennt ihn.

- `--summary` zeigt nur die Liste, `--no-comments` lässt Kommentare weg.
- `--format md` schreibt einen Bericht in Markdown, `--format json` Daten für andere Programme, `-o` in eine Datei. `VDD_LANG=de` stellt auf Deutsch um.
- `--merge-base` vergleicht den Arbeitsstand mit der gemeinsamen Basis, etwa `vdd diff --merge-base main doc`.
- `--context doc` löst die Namen von Relationszielen in anderen Dokumenten auf.
- `--exit-code` endet mit 1, wenn es Änderungen gibt, geeignet für die CI; Fehler enden immer mit 2.

Importierte und vom Build generierte Inhalte liegen nicht in Git; die Ausgabe nennt sie als nicht verglichen.
