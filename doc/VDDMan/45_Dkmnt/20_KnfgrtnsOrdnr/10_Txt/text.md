Dokumentvorlagen und Fragmenttypen liegen in **Konfigurationsordnern**. Jeder hat dieselbe Struktur:

```
.vdd/
  config.json        (optional) weitere Ordner einbinden
  templates/         Dokumentvorlagen (ganze Dokumente, „Neues Dokument aus Vorlage…“)
  types/             Fragmenttypen (einzelne Fragmente, Anlege-Dialog)
    Anforderung/
      type.json      {"name": "Anforderung", "kind": "text", "ask": ["shortText", "req:priority"]}
      meta.yaml      type: requirement
                     req:status: draft
      text.md        Das System muss …
```

**Wo VisualDocDir sucht**, in dieser Reihenfolge – bei gleichem Namen gewinnt der erste:

1. `.vdd/` im Repository-Root – der Normalfall: Dokumentation und Konfiguration liegen beim Code und werden mit ihm versioniert.
2. Die Ordner aus `.vdd/config.json`, z. B. `{"include": ["../gemeinsame-vorlagen", "Z:/Vorlagen/VDD"]}`. Relative Pfade gelten ab dem Repository-Root, absolute zeigen nach außen (etwa auf ein Netzlaufwerk für mehrere Projekte). Weil der Verweis im Repository steht, sehen VS Code, die Standalone-Anwendung und Vim dieselben Ordner.
3. Persönliche Ordner, die nicht ins Repository gehören: VS Code `visualdocdir.configDirs`, Standalone-Anwendung `configDirs` in `settings.json`, Neovim `init_options = { configDirs = { … } }`.
4. Die mitgelieferten Vorlagen und Typen (Anforderung, Testfall, Kapitel mit Einleitung).

Erlaubt sind nur lokale Ordner und Netzlaufwerke, keine URLs (Air-Gap). Ein fehlender Ordner erscheint als Hinweis im Anlege-Dialog.

**Ein Fragmenttyp** ist ein Ordner mit `type.json`:

| Feld | Bedeutung |
| --- | --- |
| `name` | Anzeigename im Dialog (leer: Ordnername) |
| `description` | Erklärung unter der Auswahl |
| `kind` | `section` (mit Überschrift) oder `text`; leer: wie der Menüeintrag, ein `text.md` mit `# …` macht einen Abschnitt |
| `ask` | Metadatenfelder, die der Dialog abfragt, in dieser Reihenfolge (leer: die Felder aus `meta.yaml`) |

Daneben optional `meta.yaml` mit Vorgaben – gewöhnliche DocDir-Metadaten wie `type`, `req:status` –, Inhaltsdateien (`text.md` …) und Unterordner als Unterfragmente. `{{title}}`, `{{alias}}` und `{{date}}` werden beim Anlegen ersetzt. Ein Typ enthält kein `name.txt`: jedes neue Fragment bekommt eine eigene URN. Ordner mit `type.json` sind keine Dokumente des Arbeitsbereichs.

Ein Typ ist nicht dasselbe wie das DocDir-Feld `type`: „Anforderung“ und „Sicherheitsanforderung“ können beide `type: requirement` setzen und unterschiedliche Felder abfragen. Das Metadaten-Formular schlägt für `type` die Werte der Fragmenttypen und des Arbeitsbereichs vor und zeigt die Gruppe des passenden Schemas zuerst.
