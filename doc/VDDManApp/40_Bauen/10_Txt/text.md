„Build“ in der Werkzeugleiste startet den DocDir-Build des Dokuments (HTML, eine HTML-Seite, PDF, Gesamtpaket, Liste) über Nix oder – ohne Nix – über Docker. Gebaut wird eine Kopie des Arbeitsbaums mit LF-Zeilenenden, Import-Eingaben werden wie in VS Code übergeben. Der Fortschritt steht in der Statuszeile; Meldungen erscheinen als Diagnosen an den Elementen, die vollständige Ausgabe unter „Build-Protokoll“ (dort lässt sich der Build auch abbrechen). „DocDir-HTML-Ansicht“ zeigt das gebaute HTML in einem eigenen Fenster und springt zum gewählten Element; fehlt es, wird es zuerst gebaut. Die Einstellungen stehen unter `build` in der Einstellungsdatei (`backend`: `auto`, `nix` oder `docker`, `dockerImage`, `nixStoreVolume`, `attribute`, `extraArgs`, `offline`).

**Docker-Image.** Im Offline-Modus (Vorgabe) wird das DocDir-Image empfohlen: Es enthält Nix, DocDir und alle Werkzeuge. Einmal mit Netz holen, danach baut VisualDocDir damit ohne Netz und ohne weitere Einstellung:

```sh
docker pull ghcr.io/sandroro/docdir:v1.1.0
```

Die Vorgabe `dockerImage: auto` nimmt dieses Image, wenn es lokal vorhanden ist und die Collection damit baubar ist: `flake.lock` nennt denselben DocDir-Stand, und die `flake.nix` hat außer DocDir, nixpkgs und Importen keine weiteren Eingänge – oder das Dokument steht in einer `docdir.toml`. Sonst gilt `nixos/nix` mit dem Store-Volume `vdd-nix`; dieses Image lädt DocDir und die Werkzeuge beim ersten Build aus dem Netz. Ein anderes Image steht mit seinem Namen in `dockerImage` (`nixos/nix:latest` erzwingt das Nix-Image). Welches verwendet wird, steht im Build-Protokoll. Jira- und DOORS-Importe laufen weiterhin mit `nixos/nix` und Netz.
