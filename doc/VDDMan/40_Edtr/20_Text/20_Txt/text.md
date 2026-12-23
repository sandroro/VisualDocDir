Geschrieben wird im Markdown-Dialekt von DocDir.
Nur tatsächlich geänderte Elemente werden gespeichert; unveränderte Inhalte bleiben Byte für Byte erhalten, sodass Git-Diffs klein bleiben.

Mit **⋯ → Quelltext bearbeiten** wird ein Element als Markdown-Quelltext angezeigt und bearbeitet; **Visuell bearbeiten** schaltet zurück.
Bei Elementen, die keine Markdown-Texte sind (HTML, CSV, Diagramme), öffnet derselbe Menüpunkt die Quelldatei.

**Strg+K** fügt einen Link ein: Ziel über alle Dokumente suchen (auch mit Filtern wie `kind:abbildung`), optional einen Relationstyp angeben.
Ohne Markierung entsteht ein Link, den DocDir automatisch beschriftet (`[][Label]`); mit Markierung wird der markierte Text zum Link.
Die Referenzdefinition am Ende des Elements wird automatisch ergänzt; angezeigt wird sofort der Name des Ziels.

**Kopieren und Einfügen** (Strg+C, Strg+X, Strg+V) behält Listen, Code, Hervorhebungen und Links, auch in anderen Elementen und Dokumenten.
Die Referenzdefinitionen eingefügter Links ergänzt der Editor im Zielelement; ist ein Label dort schon anders vergeben, bekommt der Link ein neues (`Ref2`).
Text aus anderen Programmen, etwa aus dem Browser oder aus Word, wird auf Markdown reduziert; Strg+Umschalt+V fügt ihn ohne Formatierung ein.
