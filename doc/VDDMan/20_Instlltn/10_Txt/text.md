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
| `THIRD_PARTY_LICENSES.txt` | Lizenzen der mitgelieferten Fremdkomponenten |
| `SHA256SUMS.txt` | SHA-256-Prüfsummen aller Dateien |

Ohne VS Code gibt es denselben visuellen Editor als Standalone-Anwendung, und der Language Server lässt sich in Vim und Neovim nutzen. Beide haben ein eigenes Handbuch: `VDDManApp` (`crates/vdd-app/README.md`) und `VDDManVim` (`editors/vim/README.md`).

Vor der Weitergabe ins abgeschottete Netz lassen sich die Dateien mit `sha256sum -c SHA256SUMS.txt` (unter Windows `Get-FileHash`) prüfen. Der Language Server für Windows ist mit Authenticode signiert, sofern für das Release ein Code-Signing-Zertifikat hinterlegt war; die Signatur zeigt Windows in den Dateieigenschaften. Versionen mit ungerader zweiter Zahl (z. B. `26.1.0`) sind Vorabversionen (Beta), solche mit gerader (z. B. `26.2.0`) stabile Versionen – dasselbe Schema wie im VS Code Marketplace.
