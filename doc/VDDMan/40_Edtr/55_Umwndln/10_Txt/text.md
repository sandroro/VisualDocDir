Unter **⋯ → Umwandeln**:

- **Hier teilen**: Der Text ab dem Absatz mit dem Cursor wird ein neues Element. Der erste Teil behält URN und Links; auf Wunsch erhält der neue Teil die Relation `split-from`.
- **Mit nächstem zusammenführen**: Das folgende Element wird übernommen. Links darauf werden – im Dialog vorbelegt – auf dieses Element umgehängt.
- **Tabelle in Zeilen-Elemente teilen** bzw. **Geteilte Tabelle zusammenführen**, damit einzelne Zeilen referenzierbar werden.
- **Liste in Elemente teilen** bzw. **Geteilte Liste zusammenführen** für nachverfolgbare Listenpunkte.
- **In eigenes Fragment…** (Alt+O, auch als Schaltfläche an Tabellen): macht aus der Tabelle, dem Bild oder dem Diagramm am Cursor ein eigenes Element mit Namen und Beschriftung, das im Tabellen- bzw. Abbildungsverzeichnis erscheint.

Beim Umwandeln in ein eigenes Fragment behält der Text davor URN und Links; das Objekt und der Text danach werden seine ersten Unterelemente. Der Dialog fragt Beschriftung und Namen ab und zeigt, was entsteht. Tabellen werden als CSV abgelegt. Ginge dabei Formatierung verloren, etwa Spaltenausrichtung oder Fußnoten, ist Markdown vorgewählt, und der Dialog nennt die Verluste. Bilder müssen beim Dokument liegen, nicht im Web.

Gibt es Links auf den Text, folgt der Dialog wie beim Löschen: Ohne Änderung bleiben alle Links auf dem Text, dem übergeordneten Element. Einzeln oder für alle lässt sich stattdessen das neue Element, der Text danach oder ein anderes Ziel wählen oder der Link entfernen. Danach zeigt die Vorschau alle Änderungen. **Abbrechen** beendet in jedem Schritt die ganze Umwandlung, ohne etwas zu ändern.

Umwandeln in ein eigenes Fragment, Teilen, Zusammenführen und Löschen werden in `.vdd/lineage.jsonl` protokolliert. Zeigt ein Link auf ein so entfallenes Element, bietet die Schnellkorrektur „Auf Nachfolger umhängen“ das Nachfolgeelement an.
