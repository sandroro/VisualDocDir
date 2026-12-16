Ein Alias mit `!` (DocDir `aliasScope = article`: im ganzen Artikel eindeutig, Link-Beschriftung, Kennung am PDF-Rand und im Kennungsregister) soll nur für Elemente mit ID verwendet werden (`REQ-001!`).
Trägt ein Abschnitt mit Unterelementen ohne ID ein `!`, muss die Prüfung einen Hinweis melden und eine Schnellkorrektur anbieten, die das `!` entfernt (`alias.txt` oder Umbenennen mit `git mv`), sofern der Alias unter den Geschwistern eindeutig bleibt.
Die mitgelieferten Vorlagen und die eigenen Dokumente verwenden `!` nur an IDs.
