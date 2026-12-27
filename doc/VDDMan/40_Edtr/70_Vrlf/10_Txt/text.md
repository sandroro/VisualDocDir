Neue und geänderte Elemente sind am Rand und in der Gliederung farbig markiert (Stand gegenüber dem letzten Commit).

**⋯ → Git → Verlauf…** zeigt die Commits und die Abstammung eines Elements; „vergleichen“ stellt einen Commit dem Arbeitsstand gegenüber. **⋯ → Git → Änderungen seit letztem Commit…** vergleicht das Element mit seinen Unterelementen.

**Änderungen vergleichen (Alt+G):** **Dokument ▾ → Änderungen vergleichen…** zeigt, was sich zwischen zwei Git-Ständen geändert hat.

- **Von** und **Bis** wählen die Stände: Arbeitsstand (auch noch nicht Committetes), letzter Commit, Tag, Branch, Commit oder Datum, auch direkt eingegeben, etwa `v26.1.1`, `a1b2c3d` oder `01.12.2026`. Darunter steht der ermittelte Commit. Daneben lässt sich der Umfang wählen: das Element, das Dokument oder alle Dokumente. Sind zwei Branches auseinandergelaufen, blendet „nur seit der gemeinsamen Basis“ aus, was sich nur im älteren Stand geändert hat.
- Links stehen die geänderten Elemente: neu (`+`), gelöscht (`−`), geändert (`±`) oder nur verschoben oder umbenannt (`↷`). Ein Klick springt zum Element, F7 und Umschalt+F7 zur nächsten und vorherigen Änderung. Die Schaltflächen über der Liste blenden Arten von Änderungen aus, z. B. Kommentare.
- **Fortlaufend** zeigt einen Text mit markierten Einfügungen und Löschungen, **Nebeneinander** den alten Stand links und den neuen rechts. **Formatiert** und **Quelltext** wechseln die Darstellung des Textes. Die Wahl bleibt gespeichert; in schmalen Fenstern gilt immer „Fortlaufend“.
- Ist „Bis“ der Arbeitsstand, lässt er sich hier bearbeiten: mit „Bearbeiten“ oder nebeneinander mit einem Klick in den rechten Text. Strg+Enter speichert, Esc bricht ab. „← Alten Stand übernehmen“ ersetzt den Inhalt eines Elements durch den alten. Strg+Z nimmt beides zurück. Ist „Bis“ ein Commit, ist der Vergleich schreibgeschützt.
- Der Vergleich ist eine Momentaufnahme; über der Liste steht, von wann. Neu verglichen wird nach einer Auswahl anderer Stände, nach einer Änderung im Vergleich und mit „⟳“, nicht von selbst.
- „Im Editor öffnen“ springt zum Element im Dokument. „Bericht speichern…“ schreibt das Angezeigte als eigenständige HTML-Datei.

Importierte und vom Build generierte Inhalte liegen nicht in Git; der Vergleich nennt sie als nicht verglichen.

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
