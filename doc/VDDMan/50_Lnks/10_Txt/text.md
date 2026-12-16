Auch beim Bearbeiten der Dateien selbst (`text.md`, `relations.list`, `reference.txt`, …) hilft VisualDocDir:

- hinter jedem `dd:urn:uuid:…`-Link steht der Name des Ziels (Inlay-Hint);
- beim Überfahren zeigt ein Tooltip Dokument, Alias-Pfad, Art, Relationstyp, Textauszug und Zahl der eingehenden Links;
- nach `dd:` schlägt die Vervollständigung Ziele nach Name, Alias oder URN vor, in `relations.list` mit `?rel=`;
- **Gehe zu Definition** (F12) öffnet das Ziel, **Alle Verweise suchen** (Umschalt+F12) listet die Rückwärtsreferenzen;
- Vorkommen eines `shortName` im Text werden wie bei DocDir als implizite Links erkannt.

Links in Dokumente anderer Repositories werden aufgelöst, wenn diese als Git-Submodule eingebunden oder in der Einstellung `visualdocdir.additionalRoots` eingetragen sind.
