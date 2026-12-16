# Mitgelieferte Fragmenttypen (SCH-009)

Jeder Unterordner mit `type.json` ist ein Fragmenttyp, den der Anlege-Dialog
anbietet (Auswahl „Typ“). Eigene Typen gehören nach `.vdd/types/` im
Repository-Root oder in einen Ordner aus `.vdd/config.json` (`include`);
gleichnamige Typen dort haben Vorrang vor diesen.

- `type.json`: `name`, `description`, `kind` (`section` oder `text`), `ask`
  (Metadatenfelder, die der Dialog abfragt, in dieser Reihenfolge).
- `meta.yaml`: Vorgaben für die Metadaten (DocDir-Felder wie `type`).
- `text.md` und Unterordner: Inhalt und Unterfragmente des neuen Fragments.
  `{{title}}`, `{{alias}}` und `{{date}}` werden ersetzt.
- Kein `name.txt`: jedes neue Fragment bekommt eine eigene URN.
