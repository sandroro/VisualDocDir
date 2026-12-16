Unter **⋯ → Umwandeln**:

- **Hier teilen**: Der Text ab dem Absatz mit dem Cursor wird ein neues Element. Der erste Teil behält URN und Links; auf Wunsch erhält der neue Teil die Relation `split-from`.
- **Mit nächstem zusammenführen**: Das folgende Element wird übernommen. Links darauf werden – im Dialog vorbelegt – auf dieses Element umgehängt.
- **Tabelle in Zeilen-Elemente teilen** bzw. **Geteilte Tabelle zusammenführen**, damit einzelne Zeilen referenzierbar werden.
- **Liste in Elemente teilen** bzw. **Geteilte Liste zusammenführen** für nachverfolgbare Listenpunkte.

Teilen, Zusammenführen und Löschen werden in `.vdd/lineage.jsonl` protokolliert. Zeigt ein Link auf ein so entfallenes Element, bietet die Schnellkorrektur „Auf Nachfolger umhängen“ das Nachfolgeelement an.
