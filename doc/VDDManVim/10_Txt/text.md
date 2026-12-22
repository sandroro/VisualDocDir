In Vim und Neovim gibt es keinen visuellen Editor; bearbeitet werden die Dateien der Fragmente selbst. Der Language Server `vdd-lsp` – derselbe wie in VS Code – liefert dazu Anzeigenamen hinter Links (Inlay Hints), Beschreibung des Ziels (Hover), Sprung zum Ziel und zu den Rückverweisen, Vervollständigung von Links und Meta-Daten, Diagnosen mit Schnellkorrekturen, Suche nach Fragmenten über Workspace-Symbole und DocDir-Links in Quellcode-Kommentaren. Strukturoperationen sind Befehle des Servers (`workspace/executeCommand`) und Code-Aktionen.

Die Begriffe – Fragment, Relation, Fragmenttyp, Prüfungen – erklärt das Handbuch `VDDMan` (die `README.md` der VS-Code-Extension).

> Dieses Handbuch ist ein DocDir-Dokument (`doc/VDDManVim`); die `README.md` in `editors/vim` wird daraus mit `vdd export-md` erzeugt.
