VisualDocDir muss auf Tabellen hinweisen, die im Quelltext richtig aussehen, die DocDir aber ablehnt oder anders liest:

- CSV: abweichende Zellenzahl einer Zeile, nicht geschlossene Anführungszeichen, Semikolon statt Komma als Trennzeichen, Beschriftung ohne vorausgehende Zeile aus leeren Zellen, mehrere Zeilen in `text.row.csv`.
- Markdown: `\|` außerhalb von Code, mehr Zellen als Spalten.

Führt das Problem zum Abbruch des DocDir-Builds oder zum Verlust ganzer Zeilen, muss es als Fehler gemeldet werden, sonst als Warnung. Der Hinweis muss als Diagnose an der betroffenen Zeile, in der Prüfung auf der Kommandozeile und im visuellen Editor am Element erscheinen und sagen, was DocDir daraus macht. Gibt es genau eine naheliegende Lösung, muss sie als Schnellkorrektur und im visuellen Editor als Schaltfläche angeboten werden; ohne Zutun des Nutzers darf nichts geändert werden.
