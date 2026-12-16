Geschrieben wird im Markdown-Dialekt von DocDir.
Nur tatsächlich geänderte Elemente werden gespeichert; unveränderte Inhalte bleiben Byte für Byte erhalten, sodass Git-Diffs klein bleiben.

Mit **⋯ → Quelltext bearbeiten** wird ein Element als Markdown-Quelltext angezeigt und bearbeitet; **Visuell bearbeiten** schaltet zurück.
Bei Elementen, die keine Markdown-Texte sind (HTML, CSV, Diagramme), öffnet derselbe Menüpunkt die Quelldatei.

**Strg+K** fügt einen Link ein: Ziel über alle Dokumente suchen (auch mit Filtern wie `kind:abbildung`), optional einen Relationstyp angeben.
Ohne Markierung entsteht ein Link, den DocDir automatisch beschriftet (`[][Label]`); mit Markierung wird der markierte Text zum Link.
Die Referenzdefinition am Ende des Elements wird automatisch ergänzt; angezeigt wird sofort der Name des Ziels.
