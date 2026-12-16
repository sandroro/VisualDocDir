**VisualDocDir: Neues Dokument aus Vorlage…** (auch im Kontextmenü eines Ordners) legt ein Dokument aus einer Vorlage an: Anforderungsspezifikation, Schnittstellenbeschreibung, Testspezifikation, Technische Notiz oder leeres Dokument. Die Vorlagen enthalten Gliederung, Abkürzungsverzeichnis, anzuwendende Dokumente, Trace-Tabellen und die nötigen Schemata.

**VisualDocDir: Neue Collection…** legt einen Ordner mit `flake.nix` für den DocDir-Build an. Neue Dokumente darin trägt VisualDocDir samt Schemata in die `flake.nix` ein.

Ein Dokument, das von Hand in eine Collection kopiert wurde, fehlt in deren `flake.nix` und kann nicht gebaut werden. Statt mit der Nix-Meldung „does not provide attribute“ zu scheitern, fragt **▶ Build** dann nach, ob VisualDocDir das Dokument samt der verwendeten Meta-Schemata eintragen und danach bauen soll. Die Prüfung meldet ein solches Dokument außerdem als Warnung `document-unregistered`; die Schnellkorrektur trägt es ebenso ein.

**⋯ → Als Vorlage speichern…** speichert ein Dokument oder Teildokument als Projektvorlage in `.vdd/templates`. Vorlagen aus eingebundenen und persönlichen Ordnern erscheinen ebenfalls in der Auswahl (siehe „Konfigurationsordner und Fragmenttypen“).
