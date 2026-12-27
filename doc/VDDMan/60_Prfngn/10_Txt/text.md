VisualDocDir führt die Prüfungen von DocDir beim Tippen aus und zeigt sie im Fenster **Probleme**: fehlende oder doppelte Namen, Alias-Konflikte (auch `!`-Aliase im Dokument), fehlende Inhalte, nicht auflösbare Links, veraltete Revisionen, ungültige Metadaten sowie Merge-Konfliktmarker und doppelte Sortierpräfixe nach einem Merge. Zusätzlich meldet VisualDocDir Verzeichnisnamen, die vom Namensstil des Dokuments abweichen, und warnt vor Referenzdefinitionen (`[Label]: dd:…`) direkt nach einem Absatz oder Listenpunkt: Markdown liest sie dort als Text, die Links würden in DocDir nicht aufgelöst.

Bei Tabellen weist VisualDocDir auf bekannte Probleme hin: CSV-Zeilen mit falscher Zellenzahl oder offenem Anführungszeichen (der DocDir-Build bricht ab), Semikolon statt Komma, wie es das deutsche Excel schreibt, eine Beschriftung, die DocDir nicht als solche erkennt, sowie in Markdown `\|` außerhalb von Code und überzählige Zellen. Der visuelle Editor zeigt den Hinweis direkt am Element; wo die Lösung eindeutig ist, behebt ihn „Reparieren“ (im Quelltext die Schnellkorrektur „Tabellen in dieser Datei reparieren“). Von selbst wird nichts geändert.

Auch bei Markdown sagt VisualDocDir, was DocDir anders liest als gedacht:

- **Fehler:** `<name>` im Text. DocDir hält es für ein HTML-Element, das es nicht gibt, und der Build bricht ab. Für Text schreibt man `&lt;name>` oder setzt es als Code.
- **Warnung:** eine Aufzählung oder Tabelle direkt unter einer Textzeile; ohne Leerzeile davor wird sie Teil des Absatzes. Ebenso Unterpunkte, die nicht weit genug eingerückt sind: unter `1.` braucht es drei Leerzeichen, unter `-` zwei.
- **Hinweis:** Text direkt unter einer Liste gehört für DocDir zum letzten Punkt, und jede nummerierte Liste beginnt mit 1.

„Reparieren“ im visuellen Editor behebt alles Eindeutige im Element, die Schnellkorrektur im Quelltext eine Stelle oder alle gleichen der Datei.

**Vorschläge** zeigen, was gültig ist, aber besser ginge:

- Abbildung, Bild, Diagramm oder Tabelle (als eigenes Element) ohne Beschriftung
- ID wie `REQ-001`, die nur als Text dasteht; „Verlinken“ macht daraus einen Link, der Text bleibt gleich
- Anforderung ohne Kurztext oder ohne Status
- Tabelle, Bild oder Diagramm im Fließtext; „In eigenes Fragment…“ wandelt das erste um
- Text mit mehr als 600 Wörtern; „Teilen…“ schlägt eine Stelle in der Mitte vor, die sich ändern lässt

Sie sind Hinweise und lassen `vdd check` nicht fehlschlagen. Was nicht passt, schaltet man am Hinweis oder über die Schnellkorrektur ab: „Hier ausblenden“ für dieses Element, „Regel abschalten“ für das Projekt. Das steht unter `checks` in `.vdd/config.json` und gilt für alle, die im Repository arbeiten. Zum Wiedereinschalten den Eintrag dort löschen:

```
{"checks": {"off": ["caption-missing"], "ignore": {"id-unlinked": ["urn:uuid:…"]}, "maxWords": 600}}
```

Die Regeln heißen `caption-missing`, `id-unlinked`, `requirement-incomplete`, `object-inline`, `text-long` (Grenze: `maxWords`), `list-continues` (Text direkt unter einer Liste) und `list-number` (Liste beginnt nicht mit 1). Fehler und Warnungen lassen sich nicht abschalten.

**Dokument prüfen.** *Dokument → Dokument prüfen…* listet alle Probleme des Dokuments oder aller Dokumente auf, nach Schweregrad filterbar; ein Klick springt zum Element. Auf der Kommandozeile macht das `vdd check <Pfad>`.

**DocDir-Version.** Manche Diagrammformate zeichnet erst ein neueres DocDir, Mermaid zum Beispiel ab 1.2.0. VisualDocDir ermittelt, mit welchem DocDir das Dokument gebaut würde, und meldet vor dem Build, was damit nicht geht:

- **Warnung am Diagramm:** Das verwendete DocDir zeichnet das Format nicht. Im Einfügemenü ist es gesperrt, der Tooltip nennt den Grund.
- **Hinweis „bei anderen und in der CI“:** Mit den eigenen Einstellungen funktioniert es, mit dem DocDir der `flake.lock` nicht.
- **Hinweis „nicht bestimmbar“:** etwa bei einem eigenen Fork oder einem Image ohne Versionsnummer. Gesperrt wird dann nichts.

Maßgeblich ist die `flake.lock` der Collection, sofern die Build-Einstellungen kein anderes DocDir wählen: `visualdocdir.build.useDocDirSubmodule`, ein DocDir-Image in `visualdocdir.build.dockerImage` oder `--override-input docdir …` in `visualdocdir.build.extraArgs`. Bei einem DocDir auf dem eigenen Rechner sieht VisualDocDir im Quelltext nach, was es zeichnet. Auf der Kommandozeile gilt die `flake.lock`; ein anderes DocDir nennt `vdd check --docdir <Ordner oder Version>`.

Eine ältere Collection hebt man an, indem man in ihrer `flake.nix` den Commit hinter `github:sandroro/DocDir/` ersetzt und `nix flake lock` ausführt. Danach sollten die Dokumente einmal durchgesehen werden, denn ein neues DocDir kann auch das Aussehen ändern.

Mit Strg+. stehen Schnellkorrekturen bereit, z. B. `name.txt` mit neuer URN anlegen, doppelte URN ersetzen, ungültigen Metadatenwert korrigieren oder einen Namensraum im Dokument deklarieren.
