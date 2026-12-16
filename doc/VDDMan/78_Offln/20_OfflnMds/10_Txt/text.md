Für vertrauliche Dokumente lässt sich VisualDocDir so einstellen, dass keine Komponente Daten ins Netz senden kann. Alle externen Programme – Git, Docker, Nix, Browser, PowerShell – startet VisualDocDir an einer einzigen Stelle; dort greifen die Regeln des Offline-Modus. Ein Test im Quellbaum stellt sicher, dass es keine weiteren Stellen gibt.

**Einschalten.**

- VS Code: Einstellung `visualdocdir.offline` in den Benutzereinstellungen. Ein Arbeitsbereich kann sie nicht abschalten.
- Standalone-Anwendung: **standardmäßig an.** Abschalten mit `"offline": false` in der Einstellungsdatei oder für einen Start mit `--online`; `--offline` erzwingt den Modus.
- Der Language Server `vdd-lsp` (auch für Vim und Neovim) und das Kommandozeilenwerkzeug `vdd` arbeiten immer offline.

In VS Code ist der Modus zunächst aus, weil der erste DocDir-Build ohne Offline-Image oder Binary-Cache Pakete herunterlädt. Die Standalone-Anwendung ist für das abgeschottete Netz gedacht und startet deshalb offline; dort braucht der erste Build das Offline-Image oder den Binary-Cache (oben) – oder einmal einen Start mit `--online`.

**Was im Offline-Modus gilt.**

- Git-Befehle mit entferntem Repository (`fetch`, `pull`, `push`, `clone`, `ls-remote` …). Lokale Git-Befehle – Umbenennen mit `git mv`, Status, Verlauf, Traceability-Diff – funktionieren; Git darf nur lokale Pfade verwenden.
- DocDir-Builds laufen mit `--offline`: im Docker-Container ohne Netz (`--network none`) und ohne Image-Download (`--pull never`), mit Nix ohne Substituter und ohne entfernte Builder. Dafür braucht es das Offline-Image oder den Binary-Cache (siehe oben).
- `docker pull`, `docker build`, andere Docker-Daemons (`-H`, `--context`, `DOCKER_HOST` auf einem anderen Rechner) und Netzwerkwerkzeuge wie `curl`, `wget` oder `ssh` werden abgelehnt.
- Proxy-Einstellungen aus der Umgebung (`HTTPS_PROXY`, `npm_config_https_proxy` …) werden an keines der gestarteten Programme weitergegeben.
- Links ins Netz werden nicht geöffnet. Gebaute HTML-Seiten öffnen in der DocDir-Ansicht statt im Browser.
- Abgelehnte Befehle erscheinen mit Begründung im Build-Protokoll oder als Meldung.

**Ausnahme: Importe.** Einen Jira- oder DOORS-Import startet man selbst; die Daten holt DocDir, VisualDocDir gibt nur die Parameter vor. Genau dieser DocDir-Lauf darf ins Netz (mit den Proxy-Einstellungen der Umgebung), auch im Offline-Modus; das Import-Protokoll vermerkt es mit „Offline-Modus: nur dieser DocDir-Import läuft mit Netz“. Alles andere bleibt offline.

**Immer, auch ohne Offline-Modus.**

- Keine Telemetrie, keine Downloads zur Laufzeit.
- Die DocDir-Ansicht lädt nur Dateien des gebauten Dokuments: Eine Content Security Policy blockiert Skripte, Bilder, Schriften und Formulare fremder Server sowie jede Verbindung, die eine Seite selbst aufbauen will.
- Das Fenster der Standalone-Anwendung – WebView2 (Tauri) ebenso wie Edge/Chromium ohne Tauri – startet ohne Hintergrunddienste des Browsers: keine Synchronisation, Übersetzung, Komponenten-Updates, Safe-Browsing-Listen, SmartScreen oder Absturzberichte.
- Ein Test (`tools/net-test/run.sh`, in der CI) startet die Standalone-Anwendung unter `strace`, öffnet Dokumente, Quelltext-Editor und Importseite und schlägt fehl, sobald sie eine andere Adresse als `127.0.0.1` anspricht.
