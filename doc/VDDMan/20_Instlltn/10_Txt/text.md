Die Extension wird als VSIX-Datei ausgeliefert und enthält den Language Server `vdd-lsp` für Windows und Linux; weitere Software ist für das Bearbeiten nicht nötig.

```
code --install-extension visualdocdir-<version>.vsix
```

Mit Internetzugang lässt sich die Extension auch direkt im VS Code Marketplace (in VS Code: Erweiterungen, Suche nach „VisualDocDir“) bzw. bei Open VSX (VSCodium u. a.) installieren; Beta-Versionen erscheinen dort als Vorabversion („Switch to Pre-Release Version“). Die Store-Pakete enthalten nur den Language Server der eigenen Plattform.

Zum Bauen der DocDir-Ausgaben (PDF, HTML) wird wie bisher Nix benötigt, unter Windows über Docker oder WSL.

Jede Version steht unter **GitHub Releases** des Projekts zum Download bereit:

| Datei | Inhalt |
| --- | --- |
| `visualdocdir-<Version>.vsix` | VS-Code-Extension (Windows und Linux) |
| `VisualDocDir-<Version>-windows-x64.zip` | Standalone-Anwendung für Windows, mit Language Server und Vim-/Neovim-Konfigurationen |
| `VisualDocDir-<Version>-linux-x64.tar.gz` | Standalone-Anwendung für Linux (x86_64, WebKitGTK 4.1), mit Language Server, `vdd` und Vim-/Neovim-Konfigurationen |
| `vdd-lsp-<Version>-windows-x64.exe`, `vdd-lsp-<Version>-linux-x64` | Language Server einzeln, z. B. für Vim und Neovim |
| `THIRD_PARTY_LICENSES.txt` | Lizenzen der mitgelieferten Fremdkomponenten |
| `SHA256SUMS.txt` | SHA-256-Prüfsummen aller Dateien |

Vor der Weitergabe ins abgeschottete Netz lassen sich die Dateien mit `sha256sum -c SHA256SUMS.txt` (unter Windows `Get-FileHash`) prüfen. Die Windows-Programme sind mit Authenticode signiert, sofern für das Release ein Code-Signing-Zertifikat hinterlegt war; die Signatur zeigt Windows in den Dateieigenschaften. Versionen mit ungerader zweiter Zahl (z. B. `26.1.0`) sind Vorabversionen (Beta), solche mit gerader (z. B. `26.2.0`) stabile Versionen – dasselbe Schema wie im VS Code Marketplace.
