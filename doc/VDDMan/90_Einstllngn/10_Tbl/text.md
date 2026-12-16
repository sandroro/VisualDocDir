| Einstellung | Bedeutung |
| --- | --- |
| `visualdocdir.server.path` | eigener Pfad zu `vdd-lsp` (leer: mitgelieferter Server) |
| `visualdocdir.externalUrns` | URNs von Dokumenten außerhalb des Arbeitsbereichs, die nicht als defekt gemeldet werden |
| `visualdocdir.additionalRoots` | weitere Ordner mit DocDir-Dokumenten zur Linkauflösung |
| `visualdocdir.offline` | Offline-Modus: keine Weblinks, Builds ohne Netz, Git nur lokal; nur ein selbst gestarteter DocDir-Import läuft mit Netz (nur in den Benutzereinstellungen; siehe „Offline-Betrieb“) |
| `visualdocdir.configDirs` | persönliche Konfigurationsordner mit `templates/` und `types/` (nach `.vdd/` und `.vdd/config.json`; siehe „Konfigurationsordner und Fragmenttypen“) |
| `visualdocdir.code.links`, `visualdocdir.code.extensions` | DocDir-Links in Quellcode-Kommentaren und die durchsuchten Dateiendungen |
| `visualdocdir.code.linkSearch` | Suche über alle Fragmente beim Tippen von `dd:` in einem Kommentar (Standard: an) |
| `visualdocdir.code.linkPreview` | Vorschau des markierten Fragments neben dem Editor während dieser Suche (Standard: an) |
| `visualdocdir.code.linkRelation` | Beziehung der so eingefügten Links (Standard: `implement`; leer: ohne) |
| `visualdocdir.revisionFiles` | `fragment.full.xml`-Dateien für die Revisionsprüfung (leer: automatisch suchen) |
