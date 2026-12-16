Windows kennt keine vergleichbare Isolation ohne Administratorrechte. Stattdessen liegt das Skript `vdd-firewall.ps1` bei, das in der Windows-Firewall ausgehende Verbindungen der VisualDocDir-Programme sperrt – und nur ihre. Die Regeln stehen in der Gruppe „VisualDocDir“ und sind an den Pfad der Programme gebunden; VS Code, Edge, WebView2, Git, Docker und alle anderen Programme behalten ihr Netz. Verbindungen zu `127.0.0.1`, also zum eigenen Server der Standalone-Anwendung, filtert die Windows-Firewall nicht.

- **Standalone-Paket:** Das Skript liegt neben `VisualDocDir.exe` und sperrt `VisualDocDir.exe`, `vdd-app.exe` und `vdd-lsp.exe` aus demselben Ordner:

  ```
  powershell -ExecutionPolicy Bypass -File vdd-firewall.ps1
  ```

- **VS Code:** Der Befehl „VisualDocDir: Netz für den Language Server sperren (Windows-Firewall)“ legt die Regel für den mitgelieferten Language Server an.
- Das Skript fragt nach Administratorrechten (Benutzerkontensteuerung). `-List` zeigt die Regeln, `-Remove` entfernt sie, `-Program` nennt andere Programme (mehrere durch `;` getrennt).
- Nach einem Update in einen neuen Ordner das Skript erneut ausführen; Regeln für nicht mehr vorhandene Programme räumt es dabei auf.

Grenzen: Git, Docker und Nix, die VisualDocDir startet, sind eigene Programme und werden nicht gesperrt – für sie gelten die Regeln des Offline-Modus. Das Fenster der Standalone-Anwendung (WebView2) und der Ersatz über Edge gehören zu Windows bzw. Edge; eine Regel dafür träfe jedes Programm, das sie nutzt. Dort schützen die Content Security Policy, die Regeln des Offline-Modus und die Startschalter des Fensters, die die Hintergrunddienste von WebView2 und Edge abschalten.
