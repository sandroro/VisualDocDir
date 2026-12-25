VisualDocDir muss vor dem Build melden, wenn ein Dokument ein Diagrammformat verwendet, das das DocDir des Dokuments nicht zeichnet.

- Maßgeblich ist das DocDir, das der Build mit den Einstellungen des Nutzers nehmen würde: aus der `flake.lock`, aus `external/DocDir`, aus einem eingestellten DocDir-Image oder aus einer Ersetzung in den zusätzlichen Nix-Argumenten. Liegt der Quelltext von DocDir auf dem Rechner, zählen die Formate, die er zeichnet, sonst die Version.
- Fehlt das Format, muss eine Warnung am Element erscheinen, als Diagnose, in der Prüfung auf der Kommandozeile und im visuellen Editor; das Einfügemenü muss das Format gesperrt und mit Begründung zeigen.
- Zeichnet nur das lokal eingestellte DocDir das Format, nicht aber das der `flake.lock`, muss ein Hinweis sagen, dass der Build bei anderen und in der CI fehlschlägt.
- Lässt sich die Version nicht bestimmen, darf nur ein Hinweis erscheinen und nichts gesperrt werden.

Die Prüfung darf weder das Netz verwenden noch DocDir, Nix oder Docker starten. Geänderte Einstellungen müssen in VS Code ohne Neustart wirken.
