Aus der Analyse und den Stakeholder-Aussagen ergeben sich folgende Hürden:

1. Strukturaufwand: mindestens drei Dateien pro Fragment, manuelle UUID-Erzeugung, manuelle Sortierpräfixe.
2. Bilder, Abbildungen, geteilte Tabellen und Listen erfordern verschachtelte Verzeichnisse.
3. Referenzen sind nur als UUID sichtbar; Ziel und Kontext sind ohne Suche nicht erkennbar.
4. Kein Gesamtbild: Das Dokument ist über viele Dateien verstreut und nur nach einem Nix-Build lesbar.
5. Fehler zeigen sich erst im Build.
6. Die Toolchain (Nix, nur Linux) ist für Windows-Nutzer schwer zugänglich.
