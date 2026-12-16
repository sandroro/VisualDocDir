Anzeigenamen für Referenzziele (sprechende Namen) werden nach folgender Rangfolge gebildet:

1. `shortText` aus den Metadaten, falls vorhanden,
2. erste Überschrift des Items (`# …`),
3. Beschriftung (`figcaption`, Tabellen-`caption`),
4. Alias (bei `!`-Aliasen z. B. Anforderungs-IDs).

Bei Zielen in einem anderen Dokument wird der Alias des Dokuments vorangestellt (`DDMan › Purpose and Scope`).
Sind Anzeigenamen im Kontext nicht eindeutig, wird der kürzeste unterscheidende Alias-Pfad ergänzt.
Optional kann das DocDir-Label (`§ 3.5`, `Figure 3`) vorangestellt werden, so wie es auch im PDF erscheint.
