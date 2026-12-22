Windows kennt keine vergleichbare Isolation ohne Administratorrechte. Stattdessen liegt das Skript `vdd-firewall.ps1` bei, das in der Windows-Firewall ausgehende Verbindungen der VisualDocDir-Programme sperrt – und nur ihre. Die Regeln stehen in der Gruppe „VisualDocDir“ und sind an den Pfad der Programme gebunden; VS Code, Edge, WebView2, Git, Docker und alle anderen Programme behalten ihr Netz. Verbindungen zu `127.0.0.1` filtert die Windows-Firewall nicht.

- **VS Code:** Der Befehl „VisualDocDir: Netz für den Language Server sperren (Windows-Firewall)“ legt die Regel für den mitgelieferten Language Server an.
- Das Skript fragt nach Administratorrechten (Benutzerkontensteuerung). `-List` zeigt die Regeln, `-Remove` entfernt sie, `-Program` nennt andere Programme (mehrere durch `;` getrennt).
- Nach einem Update in einen neuen Ordner das Skript erneut ausführen; Regeln für nicht mehr vorhandene Programme räumt es dabei auf.

Grenzen: Git, Docker und Nix, die VisualDocDir startet, sind eigene Programme und werden nicht gesperrt – für sie gelten die Regeln des Offline-Modus.
