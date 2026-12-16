VisualDocDir macht [DocDir](https://github.com/HENSOLDT-MDS-Division/DocDir)-Dokumente in VS Code so einfach bearbeitbar wie ein Textdokument.
DocDir speichert jedes Element eines Dokuments – Abschnitt, Absatz, Bild, Tabellenzeile – als eigenes Verzeichnis mit `name.txt`, `meta.yaml` und Inhaltsdatei und verknüpft Elemente über UUIDs.
VisualDocDir zeigt ein Dokument als fortlaufenden Text, legt die Verzeichnisstruktur im Hintergrund an und zeigt statt UUIDs sprechende Namen.

Die Dateien bleiben DocDir-konform und Git-freundlich: Unveränderte Inhalte werden nie umformatiert, Umbenennungen erfolgen mit `git mv`.

> Dieses Handbuch ist selbst ein DocDir-Dokument (`doc/VDDMan`); die `README.md` der Extension wird daraus mit `vdd export-md` erzeugt.
