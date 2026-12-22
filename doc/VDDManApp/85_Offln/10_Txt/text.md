Der Offline-Modus ist in der Anwendung **standardmäßig an**, denn sie ist für das abgeschottete Netz gedacht. Abschalten mit `"offline": false` in der Einstellungsdatei oder für einen Start mit `--online`; `--offline` erzwingt den Modus. Der erste Build braucht das Offline-Image oder den Binary-Cache – oder einmal einen Start mit `--online`. Was im Offline-Modus gilt und wie Image und Cache entstehen, beschreibt „Offline-Betrieb“ im Handbuch `VDDMan`.

Ein Klick auf einen Weblink öffnet offline keinen Browser, sondern zeigt die Adresse zum Kopieren.

**Fenster.** WebView2 (Tauri) startet ebenso wie Edge/Chromium ohne Tauri ohne Hintergrunddienste des Browsers: keine Synchronisation, Übersetzung, Komponenten-Updates, Safe-Browsing-Listen, SmartScreen oder Absturzberichte.

**Netz-Isolation unter Linux.** Im Offline-Modus isoliert sich die Anwendung samt ihrem Fenster in einem eigenen Netzwerk-Namespace – beim Linux-Paket WebKitGTK mit allen WebKit-Prozessen, in der Browser-Variante Chromium oder Edge; der Editor erreicht den lokalen Server im selben Namespace. Mit `--no-window` (nur Server, für einen fremden Browser) bleibt sie ohne Isolation, weil der fremde Browser sie sonst nicht erreichen würde.

Importe bleiben trotzdem möglich: Vor dem Wechsel in den Namespace startet die Anwendung einen kleinen Helfer, der draußen bleibt und nur die Importe ausführt, die man selbst startet. Alles andere – Fenster, Server, Builds, Language Server – bleibt im Namespace. Bricht man einen Import ab, beendet der Helfer auch das Programm. Ist die Isolation nicht verfügbar, steht das auf der Startseite.

**Firewall-Regeln unter Windows.** Das Skript `vdd-firewall.ps1` liegt neben `VisualDocDir.exe` und sperrt ausgehende Verbindungen von `VisualDocDir.exe`, `vdd-app.exe` und `vdd-lsp.exe` aus demselben Ordner:

```
powershell -ExecutionPolicy Bypass -File vdd-firewall.ps1
```

Verbindungen zu `127.0.0.1`, also zum eigenen Server der Anwendung, filtert die Windows-Firewall nicht. Das Fenster (WebView2) und der Ersatz über Edge gehören zu Windows bzw. Edge; eine Regel dafür träfe jedes Programm, das sie nutzt. Dort schützen die Content Security Policy, die Regeln des Offline-Modus und die Startschalter des Fensters.

Ein Test (`tools/net-test/run.sh`, in der CI) startet die Anwendung unter `strace`, öffnet Dokumente, Quelltext-Editor und Importseite und schlägt fehl, sobald sie eine andere Adresse als `127.0.0.1` anspricht.
