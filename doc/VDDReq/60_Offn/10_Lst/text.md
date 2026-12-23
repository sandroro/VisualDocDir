1. **Docker-Image-Größe**: Die Pipeline benötigt u. a. ConTeXt, Pandoc, PlantUML und Saxon; die Größe des Offline-Images ist zu prüfen.
2. **Projektvorlage**: Wie ein neues DocDir-Repository (Flake mit DocDir-Input) im abgeschotteten Netz initialisiert wird, ist mit der vorhandenen Infrastruktur (Bitbucket, Hydra) abzustimmen.
3. **DOORS-Import**: VisualDocDir bindet DocDirs DOORS-Import an; die Daten liefert normalerweise DocDirs Gather-Dienst (Branch `data/doors-<Name>`). Getestet ist mit Beispieldaten im Format von `gather-doors` (`tools/doors-sample`); ein Test mit einer echten Aufzeichnung steht aus. `gather-doors` direkt aus VisualDocDir braucht DocDirs DOORS-Client (`wine-doors` mit DOORS-Installer) im Nix-Store; ob er ins Offline-Image gehört, ist zu prüfen.
4. **Feste WebView2-Version**: Die Firewall-Regel (ENV-008) erfasst das WebView2 der Windows-Laufzeit nicht, weil eine Regel dafür jedes Programm träfe, das sie nutzt. Optional soll das Standalone-Paket eine feste WebView2-Version (Fixed Version Runtime, rund 180 MB) mitbringen können, die das Firewall-Skript dann gezielt sperrt; der Nachweis der Verbindungen unter Windows (Process Monitor) steht aus.
5. **Info-Panel und Layout-Modus** (EDT-023, EDT-024): Vor der Umsetzung zu bestätigen sind vier Vorschläge: zunächst nur andocken, keine schwebenden Bereiche; die Gliederung gehört ins Layout; Meta, Relationen und Kommentare sind drei einzelne Bereiche; Nummer, Kürzel und Zähler bleiben am Textrand.

**Erledigt:**

- **Revisions-Hash**: Die Revision ist der SHA-256 des kanonischen XML inklusive des von Pandoc und HTML Tidy erzeugten XHTML und lässt sich ohne DocDir-Pipeline nicht nachbilden. VisualDocDir liest die Revisionen deshalb aus der `full`-Stufe des letzten DocDir-Builds (`fragment.full.xml`); damit stimmen sie per Konstruktion mit `docdir-hash` überein (REF-008, TRC-003).
- **Lizenz**: VisualDocDir steht unter GPL-3.0-or-later (siehe NFR-006).
- **Abstammungsprotokoll**: eine Datei `.vdd/lineage.jsonl` je Git-Repository (ohne Repository je Arbeitsbereichsordner), ein JSON-Objekt je Zeile; sie wird nur ergänzt und gehört zum selben atomaren Plan wie die Strukturänderung (LIN-001, NFR-002).
- **DOORS-/Jira-Import**: Zunächst nur Anstoßen mit konfigurierbaren Zugangsdaten (siehe IMP).
- **Ablage von Importergebnissen**: Standard ist der DocDir-Workflow, optional lokal (siehe IMP-005).
- **Lokale Import-Datenbank**: Als lokale Ablage dienen ein nicht versioniertes Verzeichnis der Collection (`.vdd/import/<Alias>/data`) oder das Docker-Volume `vdd-import`; die Daten sind die JSON-Dateien von `gather-jira`, eine eigene Datenbank ist nicht nötig (IMP-005).
- **Schemata und Vorlagen**: werden mitgeliefert (siehe SCH).
- **Zusammenarbeit**: nur über Git (siehe COL).
- **Fenster der Standalone-Anwendung**: Tauri (WebView2) mit dem Feature `tauri`; es braucht zum Bauen eine MinGW-w64-Toolchain. Ohne das Feature öffnet `vdd-app` den Editor in Edge/Chromium im App-Modus; Kern, Server und Editor sind in beiden Fällen dieselben.
