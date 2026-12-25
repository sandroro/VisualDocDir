**▶ Build** in der Werkzeugleiste, **VisualDocDir: Dokument mit DocDir bauen…** oder das Kontextmenü eines Ordners baut das Dokument mit der echten DocDir-Pipeline: HTML, HTML in einer Datei, PDF, das Volltext-XML mit Revisionen, die Elementliste oder die Build-Annotationen (beide als CSV und XLSX).
Gebaut wird der aktuelle Arbeitsstand einschließlich noch nicht committeter Dateien; das Dokument muss in einer Collection mit `flake.nix` liegen.

Der Build läuft über lokales Nix oder – unter Windows üblich – über Nix in einem Docker-Container (Docker Desktop oder Rancher Desktop muss laufen). Ein Docker-Volume hält den Nix-Store, sodass nur der erste Build lange dauert. Während des Builds zeigt die Statusleiste unten links Dokument, Format und Laufzeit, der Knopf im Editor pulsiert. Danach steht dort ✓ (Klick öffnet das Ergebnis) oder ✗ (Klick öffnet das Protokoll), zusätzlich erscheint eine Meldung. Das Protokoll mit Start- und Endzeit steht in der Ausgabe „VisualDocDir Build“; das Ergebnis liegt in `.vdd/build/<Dokument>-<Format>`.
Nach einem Build des Volltext-XML prüft VisualDocDir angegebene Revisionen (`rev=`) gegen diesen Stand.

Einstellungen unter `visualdocdir.build`: Backend (`auto`, `nix`, `docker`), Docker-Image, Store-Volume, Flake-Attribut, DocDir aus dem Submodule statt aus dem in `flake.lock` festgelegten Stand (für Netze ohne GitHub; Submodule mit LF auschecken) sowie weitere `nix build`-Argumente (z. B. `--offline` im abgeschotteten Netz).

**Meldungen am Element:** Fehler aus dem Build-Protokoll und die Build-Annotationen von DocDir (z. B. Abkürzungen ohne Erklärung) erscheinen in der Ansicht „Probleme“ und im visuellen Editor direkt über dem betroffenen Element; fehlerhafte Schemadateien werden mit Zeile gemeldet. Der nächste Build ersetzt die Meldungen.

**DocDir-Ansicht:** **⧉** in der Werkzeugleiste oder ⋯ → „In DocDir-Ansicht zeigen“ öffnet daneben den HTML-Export des letzten Builds an genau diesem Element. Gibt es noch keinen, bietet VisualDocDir an, ihn zu bauen; nach jedem Build wird die Ansicht aktualisiert.

**Diagramme:** Neben dem Quelltext zeigt der Editor die Grafik aus dem letzten HTML-Build. Wurde der Quelltext seitdem geändert, auch in einem anderen Programm, weist er darauf hin; „HTML bauen“ aktualisiert die Grafik.

Damit Elementliste und Build-Annotationen verfügbar sind, schaltet die `flake.nix` die DocDir-Stufen `list` und `log-annotations` zu; neue Collections von VisualDocDir tun das automatisch.
