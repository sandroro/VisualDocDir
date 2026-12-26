Zwei Git-Stände der Dokumentation müssen sich elementweise vergleichen lassen: alle Dokumente, ein Dokument oder ein Abschnitt mit seinen Unterelementen.

- **Stände:** Commit, Branch, Tag oder Datum; als neuerer Stand auch der Arbeitsstand mit noch nicht Committetem. Ein Datum bedeutet den letzten Commit des aktuellen Branches (Hauptlinie) vor Beginn des Tages (von) oder bis zu seinem Ende (bis), in Ortszeit. Der ermittelte Commit wird angezeigt. Auseinandergelaufene Branches werden direkt verglichen, wahlweise nur ab der gemeinsamen Basis.
- **Zuordnung über die URN:** Umbenannte und verschobene Elemente gelten nicht als gelöscht und neu. Ein neues Sortierpräfix allein ist keine Änderung. Teilen und Zusammenführen werden über die Abstammung angezeigt.
- **Arten der Änderung:** neu, gelöscht, verschoben, umbenannt, Text, Bild oder Diagramm, Metadaten, Relationen, Kommentare (abschaltbar) und weitere Dateien. Was nicht verglichen werden kann, weil erst der Build es importiert oder generiert, wird genannt.
- **Kommandozeile:** Ausgabe als Text, Markdown und JSON, wahlweise mit Exit-Code für die CI.
- **Visueller Editor:** Übersicht der Änderungen mit Sprung zum Element. Die Darstellung ist umschaltbar: fortlaufend mit hervorgehobenen Einfügungen und Löschungen oder alt und neu nebeneinander. Ist der neuere Stand der Arbeitsstand, lässt er sich im Vergleich bearbeiten. Der Vergleich ist eine Momentaufnahme mit angezeigtem Zeitpunkt und wird nur durch Aktionen des Benutzers erneuert. Der Vergleich lässt sich als Bericht speichern.

Der Arbeitsbaum bleibt beim Vergleichen unberührt; Netz und DocDir-Build sind nicht nötig. Fehlt ein Stand in einem flachen Klon, sagt das eine Meldung.
