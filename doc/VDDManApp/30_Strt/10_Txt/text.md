Start mit einem Ordner:

```
VisualDocDir.exe D:\Projekte\Bremsassistent
```

Ohne Ordner zeigt die Startseite die zuletzt geöffneten Ordner, die Collections darunter und ein Feld für einen Pfad; „Durchsuchen…“ öffnet den Ordnerdialog des Systems. Die Startseite listet die Dokumente des Ordners, auch importierte (schreibgeschützt); ein Klick öffnet den Editor, Links auf andere Dokumente öffnen ein weiteres Fenster. Über „Neue Collection …“ entsteht eine Collection (Ordner mit einer von VisualDocDir gepflegten `flake.nix`; für Importe mit Daten-Branch ein Git-Repository), über „Neues Dokument …“ ein Dokument aus einer der mitgelieferten Vorlagen – mit Titel, vorgeschlagenem Verzeichnisnamen in DocDir-Kurzform und frischen UUIDs, genau wie in VS Code.

Wie in VS Code werden Texte beim Verlassen eines Elements gespeichert (UTF-8, LF), Strukturänderungen lassen sich rückgängig machen, Umbenennungen laufen über `git mv`, und Git-Status, Verlauf und Traceability stehen zur Verfügung.

Optionen: `--lang de|en`, `--port N`, `--no-window` (nur Server; die Adresse steht in der Standardausgabe), `--idle-exit SEKUNDEN`, `--offline` (Offline-Modus, siehe „Offline-Betrieb“).
