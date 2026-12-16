VisualDocDir muss einen Offline-Modus haben, in dem keine Komponente Daten ins Netz senden kann: in der Standalone-Anwendung standardmäßig eingeschaltet (abschaltbar über die Einstellung `"offline": false` oder für einen Start mit `--online`, erzwingbar mit `--offline`), in VS Code über die Einstellung `visualdocdir.offline` (nur in den Benutzereinstellungen, ein Arbeitsbereich kann sie nicht abschalten); `vdd` und `vdd-lsp` arbeiten immer offline.

Im Offline-Modus gilt für jedes gestartete Programm:

- Befehle, die das Netz brauchen, werden abgelehnt: Git-Befehle mit entferntem Repository (`fetch`, `pull`, `push`, `clone`, `ls-remote` …), `docker pull`/`build`/`push`, andere Docker-Daemons und Netzwerkwerkzeuge (`curl`, `wget`, `ssh` …).
- Container laufen mit `--network none --pull never`; Nix läuft mit `--offline`, ohne Substituter und ohne entfernte Builder; Git darf nur lokale Pfade verwenden.
- Proxy-Einstellungen aus der Umgebung (`HTTPS_PROXY`, `npm_config_https_proxy` …) werden nicht weitergegeben.
- URLs werden nicht geöffnet; Build-Ergebnisse erscheinen in der DocDir-Ansicht statt im Browser.

Einzige Ausnahme sind Jira- und DOORS-Importe, die der Benutzer selbst startet: Die Daten holt DocDir (Gather-Werkzeuge, Datenzweig des Gather-Dienstes), VisualDocDir parametriert nur. Ein solcher DocDir-Lauf (gekennzeichnet als Import) läuft mit Netz und mit den Proxy-Einstellungen der Umgebung; das Build-Protokoll vermerkt die Ausnahme. Alle anderen Programme, auch DocDir-Builds, bleiben offline.

Unabhängig vom Modus darf die DocDir-Ansicht keine Inhalte aus dem Netz laden oder senden (Content Security Policy ohne fremde Quellen, `connect-src 'none'`), und das Browserfenster der Standalone-Anwendung startet ohne Hintergrunddienste des Browsers (Synchronisation, Übersetzung, Komponenten-Updates, Absturzberichte).
