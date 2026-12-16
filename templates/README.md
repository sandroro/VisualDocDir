# Dokumentvorlagen

Mitgelieferte Vorlagen für neue DocDir-Dokumente (Anforderung SCH-005). Jede Vorlage ist eine WorkingDir mit `template.json`;
`{{title}}`, `{{alias}}` und `{{date}}` werden beim Anlegen ersetzt, alle URNs neu vergeben und Links innerhalb der Vorlage umgestellt.
VisualDocDir lädt Vorlagen nicht als Dokumente des Workspace. Projekteigene Vorlagen liegen in `.vdd/templates` (SCH-006).

`types/` enthält die mitgelieferten Fragmenttypen für den Anlege-Dialog (SCH-009, siehe `types/README.md`).
Weitere Vorlagen und Typen kommen aus den Konfigurationsordnern (SCH-008): `.vdd/` im Repository-Root,
die Ordner aus `.vdd/config.json` (`{"include": ["../gemeinsam", "Z:/Vorlagen"]}`) und persönliche Ordner aus den Einstellungen.
