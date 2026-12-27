VisualDocDir muss auf Markdown hinweisen, das im Quelltext richtig aussieht, das DocDir aber ablehnt oder anders liest:

- **Fehler**, weil der DocDir-Build abbricht: `<name>` im Text, das als unbekanntes HTML-Element gilt.
- **Warnung**, weil Struktur verloren geht: Aufzählung oder Tabelle direkt unter Text ohne Leerzeile davor, Unterpunkte, die für eine Unterliste nicht weit genug eingerückt sind.
- **Hinweis**, weil es so gemeint sein kann: Text direkt unter einer Liste, Listen, die nicht mit 1 beginnen.

Was DocDir wie gemeint liest, darf nicht gemeldet werden, z. B. eine Liste direkt nach einer Überschrift. Der Hinweis muss als Diagnose an der betroffenen Zeile, in der Prüfung auf der Kommandozeile und im visuellen Editor am Element erscheinen und sagen, was DocDir daraus macht. Gibt es genau eine naheliegende Lösung, muss sie als Schnellkorrektur und im visuellen Editor als Schaltfläche angeboten werden; ohne Zutun des Benutzers wird nichts geändert.

Der visuelle Editor muss die Probleme eines vorhandenen Dokuments oder aller Dokumente in einer Übersicht zeigen, nach Schweregrad filterbar und mit Sprung zum Element. Er selbst darf kein Markdown schreiben, das DocDir ablehnt.

Die Prüfung darf weder das Netz verwenden noch DocDir, Pandoc, Nix oder Docker starten.
