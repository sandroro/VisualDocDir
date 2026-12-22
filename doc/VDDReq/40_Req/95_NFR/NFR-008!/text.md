Die CI muss bei jedem Pull-Request und jedem Stand von `develop` und `main` prüfen:

- die GitHub-Workflows auf Syntax und Sicherheit (`actionlint`, `zizmor`): Actions auf einen Commit gepinnt, Token ohne Rechte außer den je Job begründeten, kein Token in der Git-Konfiguration, keine Ausdrücke in Skripten, Veröffentlichung ohne Cache,
- die gesamte Git-Historie auf Zugangsdaten (`gitleaks`),
- die Abhängigkeiten in `Cargo.lock` und `package-lock.json` auf bekannte Schwachstellen (`osv-scanner`), zusätzlich wöchentlich.

Akzeptierte Befunde stehen mit Begründung in der `osv-scanner.toml`. Updates der Actions und Abhängigkeiten schlägt Dependabot als Pull-Request vor, frühestens sieben Tage nach ihrer Veröffentlichung; übernommen werden sie von Hand. Dieselben Prüfungen laufen lokal mit `tools/security/check.sh`.
