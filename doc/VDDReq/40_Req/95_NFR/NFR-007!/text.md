Jede Änderung muss automatisch unter Linux und Windows gebaut und getestet werden (Tests, Clippy, Prüfung der Handbücher, Editor- und Extension-Tests, Neovim-Test, Lizenzdatei, DocDir-Build nach NFR-003).

Ein Versions-Tag `v<Version>` muss ein GitHub-Release mit VSIX (Language Server für Windows und Linux), Paketen der Standalone-Anwendung für Windows (zip) und Linux (tar.gz mit eigenem Fenster), den einzelnen Language Servern, `THIRD_PARTY_LICENSES.txt` und SHA-256-Prüfsummen erzeugen; Versionen mit Vorabkennung (`-beta.1`) erscheinen als Vorabversion. Jede Änderung am Release-Ablauf muss vor dem ersten Tag in einem Probelauf ohne Veröffentlichung gebaut werden können (alle Pakete, Prüfsummen, Release-Notizen).

Die Windows-Programme müssen mit Authenticode signiert werden, sobald ein Code-Signing-Zertifikat als GitHub-Secret hinterlegt ist; das Zertifikat darf nur im Speicher des Build-Rechners liegen, nie im Repository, in Einstellungen oder Protokollen.
