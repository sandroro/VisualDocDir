**⋯ → Element einfügen** oder **+▾** in der Werkzeugleiste fügt nach dem aktuellen Element ein:

- **Diagramme** (PlantUML, Graphviz, ditaa, Pikchr) mit lauffähigem Startinhalt, mit Beschriftung als Abbildung. Der Quelltext wird direkt im Editor bearbeitet und beim Tippen gespeichert; die Grafik rendert der DocDir-Build.
- **Tabellen** über einen Tabelleneditor mit Zeilen, Spalten und Beschriftung (`text.csv`). CSV-, Markdown- und HTML-Tabellen öffnen sich mit „Tabelle bearbeiten…“ im selben Editor; bei HTML-Tabellen bleiben verbundene Zellen (Zeilen- und Spaltenverbund) erhalten, Zellen werden als HTML bearbeitet.
- **Platzhalter** für Abkürzungsverzeichnis, Glossar, Definitionen, anzuwendende und referenzierte Dokumente sowie Trace-Tabellen. Der Editor zeigt kursiv, was DocDir voraussichtlich einsetzt.
- **Kommentare** als DocDir-Annotationen (`@Note`). Der Rand zeigt 💬 mit der Anzahl; Build-Annotationen mit `err` oder `crit` erscheinen zusätzlich über dem Text. F8 und Umschalt+F8 (oder das Menü 💬 in der Werkzeugleiste) springen zum nächsten bzw. vorherigen Element mit Kommentar; die Navigationsleiste listet unter „Kommentare“ alle Kommentare und Build-Annotationen des Dokuments, filterbar nach Schweregrad (`log:severity`: Fehler, Warnungen, Hinweise).

**YAML-Fragmente:** Elemente, die in einer `fragment.yaml` definiert sind (DocDir erzeugt daraus beim Build Verzeichnisse), zeigt der Editor wie normale Elemente – mit Nummer, Namen und Links –, aber schreibgeschützt; „fragment.yaml öffnen“ führt zur Quelle.
