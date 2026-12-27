# Changelog

Alle Komponenten (Rust-Crates, VS-Code-Extension, Web-Editor) tragen dieselbe Version.

## Unveröffentlicht

- Entwicklung (NFR-007): Gebaut und getestet wird mit Node.js 24 statt 22, dessen Unterstützung im April 2027 endet. `npm` warnt im Web-Editor, wenn das installierte Node.js zu alt ist. An der Erweiterung und der Standalone-Anwendung ändert sich nichts.

## 26.3.2 – 2026-12-27

Vergleich zwischen Git-Ständen, Prüfung von Markdown mit Vorschlägen und Reparatur, übersichtlichere Dialoge.

- Dokumentation zwischen zwei Git-Ständen vergleichen (COL-004, #37): „Dokument → Änderungen vergleichen…“ (Alt+G) zeigt je Element, was zwischen zwei Commits, Tags, Branches, Tagen oder dem Arbeitsstand neu, gelöscht, geändert, umbenannt oder verschoben ist. Die Darstellung ist umschaltbar: fortlaufend mit markierten Wörtern oder alt und neu nebeneinander, formatiert oder als Quelltext; die Wahl bleibt gespeichert. Der Arbeitsstand lässt sich im Vergleich bearbeiten, der alte Inhalt eines Elements übernehmen, beides mit Strg+Z rückgängig machen. Der Vergleich ist eine Momentaufnahme, die sich nur auf Wunsch erneuert, und lässt sich als HTML-Bericht speichern. „Änderungen seit letztem Commit…“ und „vergleichen“ im Verlauf öffnen dieselbe Ansicht statt der bisherigen Zeilenliste. Was formatiert nicht zu sehen ist (Link-Definitionen, Platzhalter), erscheint als Quelltext.
- Vergleich auf der Kommandozeile (COL-004): `vdd diff <von>[..<bis>] <Pfad>…` und `vdd diff --since <Datum> [--until <Datum>] <Pfad>…` geben dasselbe als Text, Markdown oder JSON aus.
- Windows (PLT-011): Git öffnete beim Vergleich zweier Stände, beim Traceability-Diff und beim Umbenennen in der Standalone-Anwendung Konsolenfenster. Externe Programme laufen jetzt ohne Fenster.
- Standalone-Anwendung (PLT-011): Die Leiste des Editors zeigt, welches externe Programm VisualDocDir zuletzt ausgeführt hat und ob seit dem Start etwas das Netz nutzen konnte. Ein Klick öffnet das „Programm-Protokoll“ in einem eigenen Fenster, mit Netzzugriff, Dauer und Fehlermeldung je Aufruf. Zugangsdaten sind ausgeblendet.
- Vorschau und Änderungsvergleich (PRV-001): Verschachtelte Listen, Listen oder Text direkt nach einer Überschrift, Definitionslisten, Tabellen mit Beschriftung und Trennlinien erscheinen wie in DocDir statt als Rohtext; Leerzeilen zwischen Listenpunkten teilen die Liste nicht mehr.
- Prüfung von Markdown (CHK-006, #17): VisualDocDir meldet, was DocDir ablehnt oder anders liest als gedacht: `<name>` im Text (der Build bricht ab), Aufzählungen und Tabellen direkt unter Text, zu wenig eingerückte Unterpunkte, Text direkt unter einer Liste und Listen, die nicht mit 1 beginnen. Der Hinweis erscheint am Element, als Diagnose und in `vdd check`; „Reparieren“ und die Schnellkorrektur beheben, was eindeutig ist.
- „Dokument → Dokument prüfen…“ (CHK-006): alle Probleme des Dokuments oder aller Dokumente in einer Liste mit Sprung zum Element.
- Vorschläge (CHK-007, #17): Hinweise auf Abbildungen und Tabellen ohne Beschriftung, IDs wie `REQ-001` ohne Link (mit „Verlinken“) und Anforderungen ohne Kurztext oder Status, außerdem auf Tabellen, Bilder und Diagramme im Fließtext (mit „In eigenes Fragment…“) und Texte mit mehr als 600 Wörtern (mit „Teilen…“, Grenze einstellbar). Jede Regel, die nur Hinweise gibt, lässt sich für das Projekt oder ein einzelnes Element abschalten (`.vdd/config.json`).
- Visueller Editor: Eingetipptes `<name>` wurde als `\<name>` gespeichert und ließ den DocDir-Build abbrechen; jetzt steht dort `&lt;name>`.
- `vdd check` zählt Hinweise getrennt von Warnungen.
- Handbuch (DOC-004): Der Rundgang zeigt in neuen Animationen „Dokument prüfen…“ mit Reparatur und Vorschlägen, das Umwandeln einer Tabelle in ein eigenes Element und den Änderungsvergleich; die Funktionsübersicht nennt sie.
- Visueller Editor: Kurze Einträge in „Dokument prüfen…“ und in der Auswahl der Stände beim Änderungsvergleich stehen untereinander statt nebeneinander.
- Dialoge (EDT-020): Der Relationsgraph, die Trace-Matrix und die Listenansicht zeigten zwei Bildlaufleisten, und in vielen Dialogen war „Schließen“ erst nach dem Scrollen erreichbar. Jetzt scrollt nur noch der Inhalt; Überschrift und Schaltflächen bleiben sichtbar.
- VS Code (CHK-007): Wird der Ordner `.vdd` mit einer `config.json` von außen neu angelegt, etwa durch Git, übernimmt der offene Editor sie sofort.
- VS Code: Anfragen warten, bis gerade getippter Text gespeichert ist. Bisher konnte eine Operation direkt nach dem Tippen noch den alten Text verwenden.
- Abhängigkeiten (NFR-008): serde 1.0.230, Tauri 2.13.1, prosemirror-history 1.5.3, prosemirror-view 1.44.4 und TypeScript 7. Dependabot schlägt Updates nicht mehr vor, die eine neuere Version von VS Code oder Node.js verlangen oder einen Umbau des Language Servers brauchen (`lsp-types`, `lsp-server`).

## 26.3.1 – 2026-12-26

Behebt die Veröffentlichung für Linux und Alpine in den Stores; das Programm ist unverändert gegenüber 26.3.0.

- Release (NFR-007): Der Signierschritt beschädigte die Store-Pakete für Linux und Alpine, der VS Code Marketplace lehnte sie bei 26.3.0 ab. Pakete ohne Windows-Programm bleiben jetzt unverändert, ohne Zertifikat alle. Vor dem Veröffentlichen wird die ZIP-Struktur jedes Pakets geprüft.
- Release (NFR-007): Ein manueller Start mit „publish“ auf einem anderen Branch als `main` bricht sofort mit einer Meldung ab, statt unbemerkt nur einen Probelauf zu machen.

## 26.3.0 – 2026-12-25

Info-Panel und Layout-Modus im visuellen Editor, Vorschau wie im HTML-Export, Kommentare ohne Merge-Konflikte, Umwandeln in eigene Fragmente, DocDir 1.2.0 mit Mermaid und Prüfung der DocDir-Version, alle Pakete mit `nix build`.

- DocDir 1.2.0 (Commit `1be9907`, ENV-004): Submodule, Flake, neue Collections, Schemas und die Action der CI.
- Mermaid-Diagramme (EDT-008, NFR-010): DocDir 1.2.0 zeichnet `object.mermaid`. Mermaid steht im Menü „Diagramm“, beim Umwandeln von Codeblöcken und beim Einfügen von Dateien (`.mermaid`, `.mmd`) zur Auswahl. Formeln und HTML im Diagramm lehnt DocDir ab. Der Build braucht DocDir 1.2.0; das neue Image ist etwa 1 GB groß (komprimiert).
- Prüfung der DocDir-Version (CHK-005): Verwendet ein Dokument ein Diagrammformat, das sein DocDir nicht zeichnet (Mermaid erst ab 1.2.0), warnt VisualDocDir schon vor dem Build am Element, unter „Probleme“ und in `vdd check`; im Einfügemenü ist das Format gesperrt. Berücksichtigt werden `flake.lock`, `external/DocDir`, ein eingestelltes DocDir-Image und `--override-input docdir` in den Nix-Argumenten. Funktioniert es nur mit den lokalen Einstellungen, sagt ein Hinweis, dass der Build bei anderen fehlschlägt. Neu ist `vdd check --docdir <Ordner oder Version>`.
- VS Code: Geänderte Build-Einstellungen starten den Language Server nicht mehr neu.
- Handbuch (SCH-007): Die Anhänge mit den Metadaten-Schemata fehlten, wenn `VDDMan` aus dem Editor, der Standalone-Anwendung oder mit `nix build .#VDDMan-pdf` gebaut wurde; an ihrer Stelle stand „N/A“. Jeder Build von `VDDMan` liefert jetzt das Handbuch mit den Anhängen A bis E. `VDDHandbuch` als eigene Ausgabe entfällt, das PDF der CI heißt `VDDMan.pdf`.
- Bauen mit Nix (PLT-010): `nix build` im Hauptordner baut alle Pakete nach `result`: die VS-Code-Extension mit den Language Servern für Windows und Linux, die Store-Pakete und die Standalone-Anwendung für Windows und Linux. Unter Windows funktioniert derselbe Befehl über Docker (`nix.cmd`); Rust, Node.js und MinGW müssen nicht installiert sein. Signiert wird danach (`tools/release/sign-packages.ps1`). Die Linux-Anwendung allein baut jetzt `nix build .#visualdocdir`.
- Kommentare (EDT-011, COL-005, #29): Neue Kommentare heißen nach Zeitpunkt und zufälligem Suffix (`@Note_20261224T091440Z-3f9a`) statt fortlaufend `@Note`, `@Note2`. Kommentare mehrerer Branches am selben Element führen beim Merge nicht mehr zu Konflikten. Autor (`user.name` aus Git) und Zeitpunkt werden gespeichert und angezeigt; bestehende Kommentare bleiben unverändert.
- Info-Panel (EDT-023, #13): Meta, Relationen und Kommentare des Elements am Cursor stehen in Bereichen neben dem Text, bleiben beim Scrollen stehen und lassen sich dort direkt ändern. Zugeklappte Bereiche zeigen vorhandene Relationen und Kommentare mit einem farbigen Symbol und der Anzahl an. Alt+R blendet sie ein und aus.
- Layout-Modus (EDT-024, #13): Mit Alt+L lassen sich Navigation, Meta, Relationen und Kommentare links, rechts oder unten andocken, sortieren, in der Größe ändern und ausblenden, auch mit der Tastatur. Das Layout bleibt nach einem Neustart erhalten; das Standardlayout ist wiederherstellbar.
- Rückgängig (EDT-013): Strg+Z nimmt Text- und Strukturänderungen in der umgekehrten Reihenfolge der Eingabe zurück. Bisher kam immer erst der gesamte Text an die Reihe.
- Builds mit dem DocDir-Image (ENV-002): Ein lokal vorhandenes `ghcr.io/sandroro/docdir:v1.2.0` wird ohne weitere Einstellung verwendet, auch im Offline-Modus und ohne Netz. Bisher baute VisualDocDir immer mit `nixos/nix` und scheiterte offline am Herunterladen; das DocDir-Image ließ sich auch als `dockerImage` nicht verwenden. Neue Vorgabe `auto`; die Standalone-Anwendung liest ein gespeichertes `nixos/nix` (alte Vorgabe) als `auto`. Fehlt offline etwas, nennt das Protokoll den Befehl.
- Standalone-Anwendung (PLT-009): Der Umschalter „Hell / Dunkel / System“ ist jetzt als Schaltfläche mit Symbolen auf jeder Seite sichtbar, auch bei Importen und im Build-Protokoll. Bisher war es eine kleine Auswahlliste mit dem Text „System“.
- Veröffentlichung in den Stores (NFR-007): Von 26.1.1 war im VS Code Marketplace nur das Paket für Alpine sichtbar und bei Open VSX keines, obwohl der Release-Lauf erfolgreich war. Der Lauf lädt die Plattformen jetzt nacheinander hoch, Windows zuerst, wartet, bis jede öffentlich ist, und schlägt sonst fehl.
- In eigenes Fragment umwandeln (STR-018, #16): Tabelle, Bild oder Diagramm am Cursor wird mit Alt+O oder „⋯ → Umwandeln“ ein eigenes Element mit Namen und Beschriftung. Der Text davor behält URN und Links, Objekt und Text danach werden seine Unterelemente. Ein Dialog zeigt vorher, was entsteht und welche Formatierung CSV nicht darstellen kann. Links auf den Text bleiben standardmäßig dort und lassen sich vor dem Ausführen einzeln umhängen; Abbrechen ändert nichts.
- Objektformate von DocDir (NFR-010): Endungen, Namen, Codeblock-Sprachen und Vorlagen stehen an einer Stelle; Menüs, Dateiauswahl, Export und Umwandlung folgen ihr. Ein Test vergleicht sie mit DocDir und meldet neue Formate beim DocDir-Update.
- Tabelleneditor (EDT-006): Die Beschriftung einspaltiger CSV-Tabellen erschien im DocDir-Export als weitere Zeile statt als Beschriftung.
- `|` in Zellen von Markdown-Tabellen (EDT-006): `|` in Code zerriss die Zelle beim Bearbeiten und Umwandeln, und ein im Tabelleneditor getipptes `|` verschob in DocDir die Spalten (`\|` statt `&#124;`). Betroffene Tabellen repariert „Tabelle bearbeiten…“ mit anschließendem Speichern. Auch Schema-Dokumentation und README-Export berücksichtigen das.
- Hinweise auf bekannte Probleme in Tabellen (CHK-004): CSV mit falscher Zellenzahl, offenen Anführungszeichen, Semikolons oder nicht erkannter Beschriftung und Markdown-Tabellen mit `\|` oder überzähligen Zellen werden im Fenster „Probleme“, von `vdd check` und im visuellen Editor am Element gemeldet, wo möglich mit „Reparieren“.
- Visueller Editor (CHK-002): Unter einer Build-Meldung rutschte der Inhalt des Elements in die schmale Randspalte.
- Visueller Editor in VS Code: Änderungen an einer Datei, die zugleich als Text-Tab offen ist, wurden mit dem alten Inhalt angezeigt; eine zweite Änderung konnte die erste überschreiben.
- CSV-Tabellen (EDT-006): Der Tabelleneditor hielt nach einer leeren Zeile mitten in der Tabelle die nächste für die Beschriftung und verwarf beim Speichern die übrigen. Zellen mit Zeilenumbruch oder Komma in Anführungszeichen werden jetzt auch im visuellen Editor richtig gezeigt.
- Teilen und Zusammenführen (STR-007): Zeilen in Codeblöcken, die wie Referenzdefinitionen aussehen, bleiben im Code, und mehrzeilige Fußnoten bleiben vollständig.
- Visueller Editor (EDT-001): Überschriften sind nach der Gliederungstiefe abgestuft statt alle gleich groß, und der Text hat Breite, Schrift und Zeilenabstand wie in Vorschau und HTML-Export von DocDir. Der Dokumenttitel steht jetzt bündig über dem Text.
- Vorschau (PRV-001): sieht aus wie der HTML-Export von DocDir, mit dessen Stylesheet, Überschriften nach Gliederungstiefe und IDs am Rand. Vorlagen der Collection wendet weiterhin nur DocDir an.
- Vorschau (PRV-001): Diagramme erscheinen mit der Grafik aus dem letzten DocDir-HTML-Build, geänderte als „veraltet“ beschriftet, noch nicht gezeichnete als Platzhalter mit Quelltext; ein neuer Build aktualisiert die geöffnete Vorschau, „Als HTML speichern…“ bettet die Grafiken ein.
- Diagramme (EDT-008): Der Hinweis auf eine veraltete Grafik erscheint auch, wenn der Quelltext außerhalb des Editors, während des Builds oder vor dem erneuten Öffnen geändert wurde. Bei Builds mit lokalem Nix stand als Build-Zeit 1970.

## 26.1.1 – 2026-12-23

Erste Version im VS Code Marketplace und bei Open VSX; dunkler Modus der Standalone-Anwendung, Kopieren und Einfügen mit Formatierung, Quelltext-Editor auf CodeMirror 6, DocDir 1.1.0, PDF und HTML der Projektdokumentation, Sicherheit der Lieferkette.

- Dunkler Modus der Standalone-Anwendung (PLT-009, #18): „System / Hell / Dunkel“ auf der Startseite und in den Leisten der Editoren, sofort in allen Fenstern und gespeichert. Auch visueller Editor, Dialoge und Vorschau folgen; Export und Ausdruck bleiben hell. Vorgabe ist „System“: Wer das Betriebssystem dunkel eingestellt hat, sieht den visuellen Editor ab jetzt dunkel.
- Kopieren und Einfügen (EDT-022): Listen, Code, Hervorhebungen und Links bleiben erhalten, auch zwischen Elementen, Dokumenten und Fenstern. Die Referenzdefinitionen eingefügter Links werden im Zielelement ergänzt. Bisher blieb nur der reine Text.
- Werkzeugleiste (EDT-017): Lange Zeilen in Code und Tabellen machten die Seite breiter als das Fenster; beim horizontalen Scrollen verschwand die Werkzeugleiste. Jetzt scrollen sie in ihrem Block.
- Vorschau (PRV-001): nur noch eine Bildlaufleiste. Links sind hervorgehoben und führen zum Ziel – im Dokument, in anderen Dokumenten und im Web, auch aus Tabellen und Zitaten. Zitate und Markdown in Tabellenzellen werden dargestellt statt als Quelltext gezeigt.
- Weblinks öffnen im visuellen Editor mit Strg+Klick. Im Offline-Modus zeigt die Standalone-Anwendung die Adresse zum Kopieren, statt nichts zu tun.
- Eigene Handbücher für die Standalone-Anwendung (`VDDManApp`) und für Vim/Neovim (`VDDManVim`), je mit eigener README (DOC-003); die README der VS-Code-Extension beschreibt nur noch die Extension.
- Feature-GIFs (DOC-004): Jeder Bedienschritt bleibt mindestens 1,2 Sekunden stehen, bevor der nächste folgt.
- Store-Veröffentlichung (NFR-007): Das Release baut je Plattform eine VSIX (Windows, Linux, Alpine – jeweils nur mit dem eigenen Language Server) und veröffentlicht sie im VS Code Marketplace (Secret `VSCE_PAT`) und bei Open VSX (`OVSX_PAT`); Beta-Versionen erscheinen dort als Vorabversion. Fehlt ein Token, wird der Store mit Warnung übersprungen; der Probelauf prüft nur die Tokens.
- README-Bilder im Store: `npm run package:store` setzt die Bildlinks auf den Release-Tag (`…/raw/v<Version>/editors/vscode/…`); `npm run package` behält relative Links, damit die Erweiterungsseite im abgeschotteten Netz die Bilder zeigt.
- Quelltext-Editor (PLT-007): beruht jetzt auf CodeMirror 6 statt auf einem eigenen Textfeld. Neu sind Suchen und Ersetzen (Strg+F, auch mit regulären Ausdrücken), mehrere Schreibmarken (Alt+Klick, Strg+Alt+Pfeil hoch/runter, Strg+D) und Spaltenauswahl (Umschalt+Alt+Ziehen), Einklappen, Klammerpaare, Sprung zur nächsten Diagnose (F8) und Syntaxhervorhebung mit den Sprachmodi von CodeMirror. Anzeigenamen stehen direkt hinter ihrem Link statt am Zeilenende. Strg+Klick und F12 springen wie bisher zum Ziel.
- Vervollständigung im Quelltext-Editor: findet alle Elemente der Collection (bisher nur die ersten 200) und Namen mit Umlauten; Auswahlfelder in `meta.yaml` werden mit dem ersten Wert eingefügt statt mit dem Rohtext des Platzhalters.
- Eingefügter Text mit Windows-Zeilenenden wird im Quelltext-Editor mit LF übernommen.
- Unter Windows bleibt Strg+Alt+Zeichen im Quelltext-Editor frei für AltGr: `[`, `]` und `\` mit Strg+Alt getippt (deutsche Tastatur) werden eingefügt, statt alles ein- oder auszuklappen bzw. einzurücken.
- Standalone-Anwendung unter Windows: Zugangsdaten speichern und der Ordnerdialog funktionieren auch, wenn die Anwendung aus PowerShell 7 gestartet wurde (Windows PowerShell erbte dessen Modulpfad und konnte `ConvertTo-SecureString` nicht laden).
- DocDir 1.1.0 (Commit `15770bd`, ENV-004): Submodule, Flake, neue Collections, Schemas und die Action der CI.
- DocDir kommt aus dem Fork `sandroro/DocDir`, Version 1.0.0 (ENV-004): Submodule, Flake und neue Collections verwenden Commit `b9368bd` mit aktuellem nixpkgs statt des Stands von 2023. Bestehende Collections behalten ihren in `flake.lock` festgelegten Stand. Offline-Image und Binary-Cache müssen für neue Collections neu erstellt werden.
- PDF und HTML der Projektdokumentation (DOC-006): Die CI baut alle Dokumente unter `doc/` mit der GitHub-Action von DocDir aus der neuen `docdir.toml` und stellt sie als Artefakt `documents` bereit. Eine eigene Vorlage (`tools/docdir`) bringt Titelseite, Kopf- und Fußzeile und Farben von VisualDocDir und zeigt an jeder Anforderung Kurztext, Status und Priorität.
- Handbuch mit Anhängen (SCH-007): Die CI baut `VDDHandbuch.pdf` – das Handbuch, danach jedes Metadaten-Schema als eigener Anhang A bis E mit Titelseite und Inhaltsverzeichnis. Das Handbuch allein bleibt als Nix-Paket `VDDMan-pdf`.
- Vorlagen für Metadaten (DOC-007): Karte, Tabelle und Kompakt für PDF und HTML, gewählt über die Klasse des Elements; jedes Schema-Dokument zeigt ein Beispiel in allen drei Darstellungen.
- Branching-Modell Git Flow: Entwicklung auf `develop` (nur Squash-Merge), `main` nur noch aus `release/*` und `hotfix/*`; beschrieben in `CONTRIBUTING.md`, durchgesetzt über Rulesets (`.github/rulesets`) und die CI.
- Sicherheit der Lieferkette (NFR-008): Der neue Workflow `Security` prüft Workflows, Git-Historie und Abhängigkeiten auf unsichere Einstellungen, Zugangsdaten und bekannte Schwachstellen (lokal: `tools/security/check.sh`). Actions und der Neovim-Download der CI sind auf Commit bzw. Prüfsumme gepinnt, Workflow-Token haben nur begründete Rechte, Releases entstehen ohne Cache. Dependabot schlägt Updates mit sieben Tagen Wartezeit vor; die Rulesets verlangen grüne Prüfungen und schützen die Tags `v*`. Ein eigener Workflow schlägt neue DocDir-Releases nach Prüfung von Herkunft und Inhalt als Pull-Request vor (NFR-009). Die `README.md` beschreibt alle Prüfungen. Werkzeuge mit bekannten Schwachstellen aktualisiert (`esbuild`, `jsdom`, `vsce`); sie sind nicht Teil der ausgelieferten Pakete. `serde_json` 1.0.157 behebt drei bekannte Schwachstellen, eine davon ein Stack-Überlauf durch präpariertes JSON.

## 26.1.0 – 2026-12-16

Erste öffentliche Beta: Open-Source-Unterlagen und Standalone-Anwendung für Linux im Release.

- Versionsschema wie im VS Code Marketplace: `Major.Minor.Patch` ohne Zusatz; ungerade Minor-Nummer = Vorabversion (Beta, `26.1.x`), gerade = stabile Version (`26.2.0`). Das Release markiert Vorabversionen danach.

- Veröffentlichung: englische `README.md` mit Überblick, Installation, Bauen und Haftungsausschluss (GPL-3.0-or-later ohne Gewährleistung), `CONTRIBUTING.md` (Mitarbeit, Prüfungen, Regeln, Lizenz von Beiträgen), `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1), `SECURITY.md` (vertrauliche Meldung über GitHub Private Vulnerability Reporting), Issue-Formulare und Pull-Request-Vorlage. Handbuch und Anforderungen bleiben deutsch; Beiträge auf Deutsch oder Englisch.
- Standalone-Anwendung für Linux im Release (PLT-008, NFR-007): `VisualDocDir-<Version>-linux-x64.tar.gz` mit eigenem Fenster (Tauri mit WebKitGTK 4.1), `vdd-lsp`, `vdd`, Editor, Vorlagen, Vim-/Neovim-Konfigurationen und Desktop-Eintrag, aufgebaut wie ein Installationspräfix (`tar -xzf … -C ~/.local --strip-components=1`). Gebaut auf Ubuntu 22.04 (glibc 2.35); Skript `tools/app-package/package-linux.sh`.
- Release-Probelauf (NFR-007): Ein Push auf einen Branch, der den Release-Workflow oder die Paketskripte ändert, und ein manueller Start bauen alle Pakete samt Prüfsummen und Release-Notizen als Artefakt, ohne etwas zu veröffentlichen. Die Version kommt aus `Cargo.toml`, nur ein Tag prüft sie gegen den Tag-Namen. Veröffentlichen geht auch ohne lokales Git: manueller Start auf `main` mit „publish“ legt den Tag `v<Version>` an und erstellt das Release.
- `THIRD_PARTY_LICENSES.txt` deckt jetzt auch die Linux-Anwendung mit Tauri ab (GTK-/WebKitGTK-Bindings, 316 statt 260 Komponenten).
## 26.0.0-alpha.9 – 2026-12-16

Rückfrage bei auslaufenden Sortierpräfixen.

- Sortierpräfixe (STR-002): Kommt ein neues Fragment hinter den größten zweistelligen Präfix (`90_…`) – beim Einfügen, Teilen, Duplizieren oder Verschieben –, fragt der Editor einmal: **Alle umbenennen** gibt allen Fragmenten der Ebene eine führende Null (`010_` … `090_` per `git mv`, neu `100_…`), **95_… verwenden** nutzt den freien Platz ohne Umbenennung. *Merken, solange der Editor offen ist* spart die Frage bis zum Schließen. Ist gar kein Präfix mehr frei, werden die Umbenennungen jedes Mal bestätigt (bisher geschah das stillschweigend). Neuer Server-Request `vdd/planWidened`; Vim und Neovim nutzen weiter ohne Rückfrage den freien Platz.
- Dialoge: Checkboxen stehen vor ihrem Text statt darüber (auch „Relation split-from anlegen“ beim Teilen).

## 26.0.0-alpha.8 – 2026-12-16

Sortierpräfixe hinter `90_`.

- Sortierpräfixe (STR-002): Ein neues Fragment hinter dem letzten Element `90_…` – beim Teilen, Einfügen oder Verschieben – hieß bisher `100_…`. DocDir sortiert nach dem Byte-Wert des Namens, `100_` stand damit **vor** `10_` bis `90_`. Jetzt nutzt VisualDocDir zuerst den Platz bis `99_` (`95_`, `97_`, `98_`, `99_`); erst wenn er aufgebraucht ist, nummeriert es die Ebene mit dreistelligen Präfixen neu (`010_` …, per `git mv`; URNs und Links bleiben).

## 26.0.0-alpha.7 – 2026-12-16

Aufzählungen und Nummerierungen, ruhigeres Build-Log.

- Aufzählungen und Nummerierungen (EDT-021): zwei neue Knöpfe **•≡** und **1.≡** in der Werkzeugleiste (Strg+Umschalt+8 / Strg+Umschalt+7). Gewählte Absätze eines Fragments werden zur Liste, in einer Liste der anderen Art wechselt die Art, ein zweiter Klick macht die gewählten Punkte wieder zu Absätzen; der Knopf zeigt, ob der Cursor in einer solchen Liste steht. „- “, „* “, „+ “ oder „1. “ am Absatzanfang tippen beginnt ebenfalls eine Liste. Dafür ist die Vorschau (👁) aus der Werkzeugleiste ins Menü *Dokument* gewandert (weiter Alt+P); die Leiste hat jetzt höchstens 17 Knöpfe.
- Build-Meldungen: DocDirs Stufe `log-annotations` scheitert, wenn ein Dokument gar keine Build-Meldung hat. VisualDocDir baut sie nebenbei mit und schrieb dann einen roten Nix-Fehler („error: Cannot build … dd-log-annotations …“) ins Build-Log, obwohl das Dokument fehlerfrei gebaut war. Jetzt läuft dieser Nebenbuild still; das Log meldet „Keine Build-Meldungen: Das Dokument baut ohne Warnungen.“ Andere Fehler der Stufe erscheinen wie bisher.

## 26.0.0-alpha.6 – 2026-12-16

Kopierte Dokumente beim Bauen eintragen.

- Nicht eingetragene Dokumente (STR-017): Ein von Hand in eine Collection kopiertes Dokument fehlt in deren `flake.nix`; der Build scheiterte bisher mit der unverständlichen Nix-Meldung „does not provide attribute 'packages.x86_64-linux.legacyPackages…'“. Jetzt prüft VisualDocDir das vor dem Build und bietet an, das Dokument einzutragen und danach zu bauen (Web-Editor in VS Code und Anwendung, VS-Code-Befehl „Bauen“). Eingetragen wird als Plan in die `flake.nix` – mit den Meta-Schemata, die seine Fragmente verwenden (eigene unter `schemas/` oder die mitgelieferten, die dann angelegt werden). Von Hand geschriebene Einträge, auch mehrzeilige und `inherit`, gelten als eingetragen. Zusätzlich meldet die Prüfung eine Warnung `document-unregistered` mit derselben Schnellkorrektur (auch in Vim/Neovim).
- Cursor springt nicht mehr: Ein Klick auf **⋯** (oder ein anderes Bedienelement) am Rand eines Fragments setzte den Cursor an den Anfang des Fragments. „⋯ → Umwandeln → Hier teilen“ fand dadurch keine Teilungsstelle mehr („Den Cursor in den Absatz setzen …“), und auch vor „Mit nächstem zusammenführen“ ging die Cursorposition verloren. Klicks am Rand behalten jetzt Fokus und Cursor, wie die Werkzeugleiste.

## 26.0.0-alpha.5 – 2026-12-16

IDs tauschen mit Vorschau, ein gemeinsames Nix-Flake.

- IDs tauschen (STR-016): Auf Ebenen mit fortlaufenden IDs (`SN-01!` …), die DocDir nach dem Namen sortiert, tauscht „nach oben/unten verschieben“ (Alt+↑/↓, „⋯ → Anordnen → ID mit vorheriger/nächster tauschen…“) die IDs der beiden Nachbarn. Vorher zeigt eine Vorschau die Links auf beide (sie bleiben gültig, weil sie über die URN auflösen) und jede Erwähnung der IDs im Klartext – in Texten, Metadaten und Quellcode mit DocDir-Links – mit Datei, Zeile und alt → neu; jede Erwähnung lässt sich abwählen, Referenzlabels bleiben. Der Tausch benennt über einen temporären Namen mit `git mv` um, wird in `.vdd/lineage.jsonl` protokolliert und lässt sich in einem Schritt rückgängig machen. Hat sich eine Datei seit der Vorschau geändert, wird der Tausch abgelehnt. In Vim/Neovim `:VddSwapUp`/`:VddSwapDown` (ohne Argument die Vorschau, `replace` oder `keep` tauscht) und die Code-Aktion „IDs von … tauschen (Vorschau)“.
- Ein Flake für alles: Das Flake in `tools/nix` ist im Flake des Repositorys aufgegangen (flake-parts im Dendritic-Pattern, Module weiter in `tools/nix/modules`, die Dokumente in `docs.nix`). `nix build` baut die Linux-Anwendung, `nix build .#VDDReq-html` die Spezifikation, `nix develop` bzw. `direnv allow` öffnet die Dev-Shell; als Flake-Eingabe genügt die Repository-Adresse ohne `?dir=tools/nix`. Die Dokumente bauen weiter mit DocDirs eigenem nixpkgs, Anwendung und Dev-Shell mit nixos-26.11.
- Lock neuer Collections: eigene Datei `crates/vdd-core/src/collection.flake.lock` mit nur DocDir und dessen nixpkgs; ein Test hält sie mit dem `flake.lock` des Repositorys gleich. Neue Collections erhalten unverändert dieselben Stände.
- CI: Der Nix-Job wertet zusätzlich die Dokumente und die Dev-Shell aus.
- Web-Editor-Tests: `npm test` baut das Editor-Bundle vorher selbst (die Tests liefen sonst gegen ein veraltetes Bundle); fehlt das Submodule `external/DocDir`, nennen die Korpus-Tests die Ursache.

## 26.0.0-alpha.4 – 2026-12-16

Anlege-Dialog mit Name und Metadaten, frei konfigurierbare Fragmenttypen und Konfigurationsordner.

- Anlege-Dialog (STR-015): „Abschnitt danach“, „Text danach“, „Unterabschnitt darin“ und „Text darin“ (auch über die Tastenkürzel) fragen Name bzw. ID und Metadaten ab, bevor das Fragment entsteht. Standard bleibt „Wie Nachbarelement“ (Felder des vorherigen Elements, `type` übernommen, `req:status: draft`); wahlweise ein Fragmenttyp mit eigenen Feldern und Vorgaben. Auswahlfelder zeigen die Werte der Schemata, vergebene Namen werden abgelehnt. In Vim/Neovim `:VddNew Typ [Titel]` und Code-Aktionen „Neu nach …“.
- Fragmenttypen (SCH-009): Ordner mit `type.json` (`name`, `description`, `kind`, `ask`), optional `meta.yaml` mit DocDir-Metadaten als Vorgabe, Inhalt und Unterfragmenten; `{{title}}`, `{{alias}}`, `{{date}}` werden ersetzt, jedes neue Fragment bekommt eine eigene URN. „⋯ → Anordnen → Als Fragmenttyp speichern…“ legt einen Typ in `.vdd/types` an. Mitgeliefert: Anforderung, Testfall, Kapitel mit Einleitung (`templates/types`). Das Metadaten-Formular nimmt Vorschläge und Schema für `type` aus den Typen und dem Arbeitsbereich statt aus einer festen Tabelle.
- Konfigurationsordner (SCH-008): Vorlagen (`templates/`) und Typen (`types/`) kommen aus `.vdd/` im Repository-Root, aus den Ordnern in `.vdd/config.json` (`include`, relativ oder absolut, z. B. Netzlaufwerk), aus persönlichen Ordnern (`visualdocdir.configDirs`, `configDirs` der Standalone-Anwendung, `initializationOptions.configDirs`) und zuletzt aus den mitgelieferten; bei gleichem Namen gewinnt der erste. Nur lokale Pfade, keine URLs.
- Neovim-Test: findet die Fragmente der Test-Collection nur noch über deren eigene URNs (neue Fragmente mit zufälliger URN konnten verwechselt werden).
- Einstellungstabelle im Handbuch: `visualdocdir.offline` beschreibt die Import-Ausnahme aus 26.0.0-alpha.3.

## 26.0.0-alpha.3 – 2026-12-16

Standalone-Anwendung offline als Standard, Importe trotzdem möglich; `!` nur noch an IDs.

- Offline-Modus der Standalone-Anwendung standardmäßig an (ENV-006): abschalten mit `"offline": false` oder für einen Start mit `--online`, `--offline` erzwingt ihn. Die Startseite nennt den Modus.
- Importe auch im Offline-Modus (ENV-006): Ein Jira- oder DOORS-Import, den man selbst startet, führt genau diesen DocDir-Lauf mit Netz aus (Proxy-Einstellungen der Umgebung bleiben); das Import-Protokoll vermerkt die Ausnahme. In VS Code gilt dieselbe Regel für `visualdocdir.offline`. Alle anderen Programme, auch Builds, bleiben offline.
- Netz-Isolation unter Linux mit Importen (ENV-007): Die isolierte Anwendung startet vor dem Wechsel in den Namespace einen Helfer, der draußen bleibt und nur Importe ausführt; ein Relay reicht ihm Ein- und Ausgabe, Umgebung und Arbeitsverzeichnis weiter, ein Abbruch beendet das Programm. Test `import_helper` (auch in der CI).
- Fenster der Standalone-Anwendung (ENV-008): WebView2 (Tauri) startet jetzt mit denselben Schaltern wie das Edge-Fenster – keine Hintergrund-Netzdienste, Komponenten-Updates, Safe-Browsing-Listen, SmartScreen, Absturzberichte oder Übersetzung.
- Netztest (ENV-008): `tools/net-test/run.sh` startet die Anwendung unter `strace`, öffnet Dokumente, Quelltext-Editor und Importseite in Chromium und schlägt bei jeder Verbindung außer zu `127.0.0.1` fehl; läuft in der CI.
- `!` am Alias nur für IDs (STR-014): Das `!` bedeutet in DocDir „Alias gilt im ganzen Dokument“ und macht ihn zur Link-Beschriftung und zur Kennung am PDF-Rand. An Abschnitten ohne ID meldet die Prüfung einen Hinweis (`alias-scope-container`), die Schnellkorrektur entfernt das `!`. Die Container in VDDReq (`15_SN`, `20_Anlys`, `40_Req`, `40_SchmDef`, `60_Offn`) und in den Vorlagen (Bedürfnisse, Anforderungen, Schnittstellen, Testfälle) tragen kein `!` mehr; Links darauf zeigen wieder die Abschnittsnummer. Das Handbuch erklärt das `!`.

## 26.0.0-alpha.2 – 2026-12-04

Sicherheit für vertrauliche Dokumente: keine Daten ins Netz.

- Netzzugriffe an einer Stelle (ENV-005): Alle externen Programme (Git, Docker, Nix, Browser, PowerShell) starten nur noch über `vdd_core::proc` bzw. `proc.ts` in der Extension; URLs werden nur dort geöffnet. Ein Test weist Programmstarts, Netzbibliotheken und `openExternal` an jeder anderen Stelle zurück.
- Offline-Modus (ENV-006): Einstellung `visualdocdir.offline` (nur Benutzereinstellungen), in der Standalone-Anwendung `offline` bzw. `--offline`; `vdd` und `vdd-lsp` arbeiten immer offline. Importe, Git-Befehle mit entferntem Repository, `docker pull`/`build`, fremde Docker-Daemons und Netzwerkwerkzeuge werden abgelehnt; Container laufen mit `--network none --pull never`, Nix mit `--offline` ohne Substituter und entfernte Builder, Git nur mit lokalen Pfaden; Proxy-Variablen werden nicht weitergegeben; Weblinks werden nicht geöffnet, gebaute HTML-Seiten öffnen in der DocDir-Ansicht.
- Netz-Isolation unter Linux (ENV-007): `vdd-lsp` läuft immer in einem eigenen Netzwerk-Namespace nur mit Loopback (ohne Root-Rechte); im Offline-Modus auch die Standalone-Anwendung samt Browserfenster und die Programme, die die Extension startet (`vdd-lsp --isolated`). VS Code, Neovim und Vim selbst bleiben unberührt. Ist die Isolation gesperrt (AppArmor), erscheint ein Hinweis.
- Firewall-Regeln unter Windows (ENV-008): `vdd-firewall.ps1` (im Paket und in der VSIX) sperrt ausgehende Verbindungen nur für `VisualDocDir.exe`, `vdd-app.exe` und `vdd-lsp.exe`; in VS Code als Befehl „Netz für den Language Server sperren (Windows-Firewall)“. Andere Programme bleiben unberührt.
- DocDir-Ansicht in VS Code und in der Standalone-Anwendung mit Content Security Policy: keine Skripte, Bilder, Schriften oder Verbindungen von fremden Servern.
- Das Browserfenster der Standalone-Anwendung (Edge/Chromium) startet ohne Synchronisation, Übersetzung, Komponenten-Updates, Absturzberichte und andere Hintergrunddienste.
- CI prüft die Isolation unter Linux und die Firewall-Regeln unter Windows.
- Handbuch: Kapitel „Offline-Betrieb“ um Offline-Modus, Netz-Isolation und Firewall-Regeln erweitert.
- Standalone-Anwendung für Linux (PLT-008): `nix build ./tools/nix` baut sie mit eigenem Programmfenster (Tauri mit WebKitGTK), Editor, Vorlagen, `vdd-lsp`, `vdd`, Vim-/Neovim-Konfigurationen und Desktop-Eintrag; `nix run ./tools/nix -- <Ordner>` startet sie. Die Variante `visualdocdir-browser` öffnet den Editor in Chromium/Edge. Für NixOS und Home Manager gibt es die Module `modules.nixos.visualdocdir` und `modules.homeManager.visualdocdir`. Das Flake `tools/nix` ist mit flake-parts im Dendritic-Pattern aufgebaut (eine Datei pro Feature unter `tools/nix/modules`, importiert mit import-tree). Im Offline-Modus ist das ganze Fenster samt WebKit-Prozessen vom Netz isoliert.
- Links im Quellcode per Suche (TRC-006): Tippt man in einem Kommentar `dd:`, öffnet sich eine Freitextsuche über alle Fragmente (Name, Pfad, ID); die Auswahl fügt `dd:urn:uuid:…?rel=implement` ein.
  - VS Code: Schnellauswahl, auch als Befehl „DocDir-Link einfügen (Suche)“; Einstellungen `visualdocdir.code.linkSearch` und `visualdocdir.code.linkRelation`. Jeder Eintrag zeigt Elementart und Textanfang, der markierte erscheint als Vorschau neben dem Editor und schließt danach wieder (`visualdocdir.code.linkPreview`). Die Vervollständigung bietet die Link-Ziele im Quellcode nicht mehr zusätzlich an, solange die Suche an ist.
  - Neovim: über `vim.ui.select`, also z. B. Telescope; aus dem Normalmodus mit `:VddLink`; Optionen `link_picker` und `link_rel`. `code_filetypes` umfasst jetzt dieselben Sprachen, die der Server durchsucht (auch Kotlin, Swift, Scala, JSX/TSX, Vue, Nix, Shell, Lua, Ruby, SQL, PowerShell, jq, XSLT); ebenso die coc.nvim-Konfiguration für Vim.
  - Vue-Dateien (`.vue`) werden standardmäßig nach Code-Links durchsucht, Kommentare im Template (`<!-- -->`) und im Skript zählen.
  - Die Vervollständigung liefert zu jedem Ziel die Inhaltsdatei des Fragments mit (`data.file`), für Vorschauen in Editoren.
- Entwicklung: Dev-Shell mit Rust (rustc, cargo, clippy, rust-analyzer) und Node.js 22 für Nix (`tools/nix`), automatisch mit direnv (`.envrc`, `direnv allow`). Sie hat ein eigenes Lock, damit sich das `flake.lock` neuer Collections nicht ändert.

## 26.0.0-alpha.1 – 2026-12-03

Erste Major-Version (Alpha): alle geplanten Phasen sind umgesetzt; JetBrains ist als ungeplante Funktion zurückgestellt.

- Kommentare abarbeiten (EDT-018): Kommentarliste im Navigationsbereich mit Filter nach Schwere, nächster/vorheriger Kommentar mit F8/Umschalt+F8, Kommentarmenü (Alt+C) und Knopf 💬 in der Werkzeugleiste.
- Strukturänderungen sind atomar (NFR-002): Ein Plan wird vor dem Ausführen gegen den aktuellen Stand geprüft (veraltete Pläne werden abgewiesen), Dateien werden über temporäre Dateien geschrieben, und bei einem Fehler wird der Ausgangszustand wiederhergestellt – in VS Code, in der Standalone-Anwendung und im Language Server.
- Kompatibilität mit DocDir automatisch geprüft (NFR-003): Alle Vorlagen und DocDir-Beispiele werden mit allen Strukturoperationen bearbeitet und mit DocDir gebaut.
- Behoben: Tabellenüberschriften in `text.csv` wurden nicht im DocDir-Format geschrieben (Leerzeile und einzelnes Feld statt einer Zeile leerer Felder und einer auf Spaltenbreite aufgefüllten Überschrift); DocDir brach den Build ab. Betroffen waren der Tabelleneditor, „Tabelle zusammenführen“ und die Vorlage *Schnittstellenbeschreibung*. Die alte Form wird weiterhin gelesen.
- Linux (PLT-005): Die VSIX enthält den Language Server auch für Linux (statisch gelinkt); Tests, Clippy und der Neovim-Test laufen unter Linux (`tools/linux-test/run.sh`).
- CI und Releases (NFR-007): GitHub Actions bauen und testen jede Änderung unter Linux und Windows; ein Versions-Tag erzeugt ein GitHub-Release mit VSIX, Windows-Paket, den Language Servern, Lizenzdatei und Prüfsummen. Die Windows-Programme werden mit Authenticode signiert, sobald ein Code-Signing-Zertifikat als Secret hinterlegt ist.
- Lizenzen der Fremdkomponenten (NFR-006): `THIRD_PARTY_LICENSES.txt` (erzeugt von `tools/licenses/generate.mjs`) liegt der Extension und dem Paket bei, zusammen mit `LICENSE`.
- Menüs aufgeräumt: Nicht verfügbare Einträge hinterlassen keine Leerzeilen mehr (Trennlinien nur noch zwischen Gruppen), es ist immer nur ein Eintrag hervorgehoben (die Maus nimmt den Tastaturfokus mit), Tastenkürzel stehen rechtsbündig vor dem Untermenü-Pfeil, Erläuterungen erscheinen als Tooltip statt in der Kürzelspalte.
- Metadaten-Dialog neu gestaltet (EDT-009): lesbare Feldnamen und Werte statt Schema-Schlüsseln, Feldname links und Eingabe rechts, das Schema des Elementtyps zuerst und in Schema-Reihenfolge, selten genutzte DocDir-Felder über „+ Feld hinzufügen“, Schemata ohne Bezug zum Element (z. B. Glossar bei einer Anforderung) unter „Erweitert“, Umschalter für wenige kurze Werte (z. B. Priorität), Relationen mit Anzeigenamen und eingehenden Relationen, feste Kopf- und Fußzeile mit Strg+Enter zum Speichern.
- Keine UUIDs mehr in der Oberfläche: Untertitel des Dokuments, Tooltip am Fragmentrand und Knoten im Relationsgraph zeigen nur noch Alias und Pfad.
- Code-Links: Verschachtelte Git-Repositories werden wie Submodule nicht nach Links durchsucht.
- Anforderungen: JetBrains in „Ungeplante Funktionen“ verschoben; das Abstammungsprotokoll (`.vdd/lineage.jsonl` je Repository) ist als offener Punkt erledigt.

## 0.20.0 – 2026-12-03

Phase 6: Vim und Neovim.

- Strukturoperationen im Language Server für Editoren ohne visuellen Editor (PLT-003): Abschnitt oder Unterabschnitt einfügen, verschieben, ein- und ausrücken, `text.md` ab einer Zeile teilen, mit dem folgenden Fragment zusammenführen, löschen (zeigen Links darauf, wird entschieden: entfernen oder unaufgelöst lassen) und IDs erweitern – als Code-Aktionen und als Befehle (`workspace/executeCommand`). Der Server plant wie bisher und lässt die Änderung vom Editor ausführen (`workspace/applyEdit`), danach öffnet er das betroffene Fragment. Importierte Dokumente bleiben schreibgeschützt; Editoren ohne Dateioperationen erhalten eine klare Meldung.
- Neovim-Konfiguration `editors/vim/nvim/visualdocdir.lua` (ab Neovim 0.10): startet den Server für Fragmente und Quellcode, Anzeigenamen als Inlay Hints, Befehle `:VddSection`, `:VddSubsection`, `:VddUp`, `:VddDown`, `:VddIndent`, `:VddOutdent`, `:VddSplit`, `:VddMerge`, `:VddDelete`, `:VddWidenIds`; geänderte Dateien werden gleich mit LF gespeichert. Geprüft mit Neovim 0.12 (`tools/vim-test/run.sh`).
- Beispielkonfiguration für Vim mit coc.nvim (`editors/vim/vim/`).
- Das Paket der Standalone-Anwendung enthält jetzt auch den Language Server `vdd-lsp.exe` und die Vim-/Neovim-Konfigurationen.
- Handbuch: neues Kapitel „Vim und Neovim“.

## 0.19.0 – 2026-12-03

Phase 5: Standalone-Anwendung mit vollem Funktionsumfang, Quelltext-Editor, Rundgang zur Traceability im Quellcode.

- Startseite der Standalone-Anwendung (PLT-006): neue Collections und neue Dokumente aus den mitgelieferten Vorlagen (Verzeichnisname wird aus dem Titel vorgeschlagen), „Durchsuchen…“ mit dem Ordnerdialog des Systems, Collections unter den zuletzt geöffneten Ordnern, verständliche Meldung bei fehlendem Ordner.
- DocDir-Build in der Standalone-Anwendung (PLT-006): HTML, eine HTML-Seite, PDF, Gesamtpaket und Liste über Nix oder Docker, im Hintergrund mit Fortschritt; Meldungen erscheinen am Element, die vollständige Ausgabe auf der Seite „Build-Protokoll“ (mit Abbrechen); die DocDir-HTML-Ansicht öffnet in einem eigenen, abgeschotteten Fenster. Einstellungen unter `build` in `settings.json`.
- Jira- und DOORS-Importe in der Standalone-Anwendung (PLT-006): eigene Seite zum Einrichten und Abrufen, Zugangsdaten im Schlüsselspeicher des Betriebssystems (Windows: DPAPI, Linux: Secret Service, macOS: Schlüsselbund), an die Werkzeuge nur als temporäre Dateien.
- Fertiges Paket für Windows: `tools/app-package/package.sh` erzeugt `VisualDocDir-<Version>-windows-x64.zip` mit Programm, `WebView2Loader.dll`, Editor und Vorlagen.
- Quelltext-Editor (PLT-007): Fragmentdateien und Quellcode mit Syntaxhervorhebung, Anzeigenamen hinter Links, Diagnosen, Vervollständigung (Platzhalter wie `implement` werden vorbelegt und markiert), Beschreibung des Ziels an der Schreibmarke und Sprung zum Ziel (F12, Strg+Klick); Reiter für die Dateien eines Fragments, Rückkehr in die visuelle Ansicht.
- Rundgang in Bildern: neue Animation *Traceability im Quellcode* (DOC-005) – Code-Stellen am Element, Anzeigename im Quelltext, neue Verknüpfung per Vervollständigung.
- Behoben (Extension und Standalone-Anwendung): Hatte eine Collection einen Import mit Daten-Branch, aber kein Git-Remote, scheiterte jeder Docker-Build und die DOORS-Umwandlung an der Windows-Pfadangabe `git+file://C:/…` in der `flake.nix`. Für den Container wird dieser Eingang jetzt durch den (ohnehin überschriebenen) lokalen Datenpfad ersetzt.
- Behoben (Extension und Standalone-Anwendung): Der Build eines importierten Dokuments suchte das Flake-Attribut unter dem Alias der Anzeigekopie (z. B. `DEMO`) statt unter dem Namen des Imports (`Tickets`).
- Die Startseite der Standalone-Anwendung zeigt auch importierte Dokumente (schreibgeschützt).
- Behoben: Die Vervollständigung im Quelltext-Editor fügte Platzhalter wörtlich ein (`${1:implement}`) und filterte die Vorschläge nicht nach dem Getippten; Ligaturen (`->` als Pfeil) sind im Quelltext abgeschaltet.
- Behoben: „Dokument öffnen“ in der Standalone-Anwendung meldete „nicht autorisiert“. Formulare wurden ohne Herkunftsangabe gesendet (`Referrer-Policy: no-referrer` führt zu `Origin: null`) und deshalb abgewiesen; jetzt gilt `same-origin`.

## 0.18.0 – 2026-12-03

Phase 5: Tauri-Fenster für die Standalone-Anwendung; neue Anforderungen eingeplant.

- Die Standalone-Anwendung hat ein eigenes Programmfenster (Tauri mit WebView2, PLT-004): ein Fenster je Dokument, der Titel folgt dem Dokument, das Fenster navigiert nur innerhalb der Anwendung, fremde Links öffnen im Standardbrowser, die Anwendung endet mit dem letzten Fenster. Bauen mit `cargo build --release -p vdd-app --features tauri` (braucht MinGW-w64); ohne das Feature bleibt Edge/Chromium im App-Modus.
- Behoben: Zwei gleichzeitig gestartete Instanzen sperrten sich gegenseitig aus („access denied“ beim Öffnen eines Dokuments), weil Cookies pro Rechner und nicht pro Port gelten. Das Cookie trägt jetzt den Port im Namen; eine abgelaufene Sitzung erklärt sich mit einer verständlichen Seite.
- Neue Anforderungen: voller Funktionsumfang der Standalone-Anwendung mit neuen Collections und Dokumenten, Dateidialog, DocDir-Build, Importen und fertigem Paket (PLT-006), Quelltext-Editor (PLT-007), Rundgang zur Traceability im Quellcode (DOC-005).
- Repository-URL in den Paketbeschreibungen; die VSIX behält relative Bildpfade, damit die GIFs offline sichtbar sind.

## 0.17.0 – 2026-12-02

Phase 5: Standalone-Anwendung; Feature-Dokumentation mit GIFs.

- Standalone-Anwendung `vdd-app` (PLT-004): derselbe Editor ohne VS Code – Kern und Language Server im Programm, Fenster über Edge/Chromium im App-Modus. Startseite mit Dokumenten und zuletzt geöffneten Ordnern, Speichern, Strukturänderungen mit Rückgängig, `git mv`, Git-Status und Verlauf, Traceability, eigene Tastenkürzel in `settings.json`. Lokaler Server nur auf 127.0.0.1 mit Token, Cookie und Host-/Origin-Prüfung. Noch ohne DocDir-Build und Importe; die Tauri-Hülle folgt, sobald die Toolchain dafür bereitsteht.
- Feature-Dokumentation mit GIFs (DOC-004): neues Handbuchkapitel *Rundgang in Bildern* mit sechs Animationen (Editor, Struktur, Link, Relationsgraph, Trace-Matrix, Diff). Die GIFs entstehen reproduzierbar und offline mit `node tools/feature-gifs/record.mjs` an einem Beispiel; DocDir zeigt das letzte Bild (`object.png`), README und Marketplace die Animation (`animation.txt`).
- Behoben: Globale Tastenkürzel wie Strg+Eingabe (Text-Fragment danach) und Alt+↑/↓ (verschieben) wirkten im Text nicht, weil die Grund-Tastenbelegung des Editors sie vorher abfing.
- Verschieben innerhalb einer nach Namen sortierten Ebene (z. B. Anforderungen `REQ-001!` …) meldet jetzt, dass die Reihenfolge aus den Namen folgt, statt scheinbar nichts zu tun.

## 0.16.0 – 2026-12-02

Phase 4 abgeschlossen: Relationen im Graph bearbeiten, Graph als PlantUML, Traceability-Diff.

- Relationen im Graph bearbeiten (TRC-008): Element auf Element ziehen legt eine Relation an (Typ aus kurzem Menü), Pfeil auf ein anderes Element ziehen hängt sie um; Menü der Relation mit Springen, Bestätigen, Typ ändern, Ziel ändern und Entfernen; *Relation hinzufügen…* zu beliebigen Elementen.
- Graph ins Dokument übernehmen (TRC-009): der gezeigte Ausschnitt als PlantUML-Objektdiagramm (`object.plantuml`) nach dem Element, wahlweise als Abbildung; *PlantUML kopieren*.
- Traceability-Diff (TRC-010): neue, entfernte und zu prüfende Relationen gegenüber einem Branch, Tag oder Commit (Ziel geändert oder `rev=` veraltet); `vdd trace-diff <Stand> <Dokumente> [--fail-on-check]` für die CI. Der Stand wird über `git archive` gelesen, der Arbeitsbaum bleibt unberührt.
- Neue Anforderung: Feature-Dokumentation mit GIFs (DOC-004).

## 0.15.0 – 2026-12-02

Phase 4: Traceability im Quellcode (TRC-006, VS Code).

- DocDir-Links in Quellcode-Kommentaren (`// dd:urn:uuid:…?rel=implement`) mit Namen hinter dem Link, Tooltip, Sprung ins Dokument (F12), Vervollständigung nach `dd:` (setzt `?rel=implement`) und Warnung bei nicht auflösbarem Ziel. Nur Kommentare zählen, nicht Zeichenketten.
- Rückwärtsreferenzen: Code-Stellen in *Alle Referenzen suchen* und am Fragment als `</> n` (Klick öffnet die Stelle).
- Eigener Index der Code-Links, bei Dateiänderungen einzeln aktualisiert; Einstellungen `visualdocdir.code.links` und `visualdocdir.code.extensions`.
- `vdd code-links <Verzeichnis> [<Dokumente>]` listet alle Code-Links und schlägt bei nicht auflösbaren fehl (CI).
- Die Module von VisualDocDir verweisen selbst auf ihre Anforderungen; ein Test prüft, dass alle Verweise auflösen.

## 0.14.0 – 2026-12-02

Übersichtliche Menüs und anpassbare Tastenkürzel.

- Menü des Fragments (⋯, Alt+E) gekürzt und gruppiert: Einfügen ▸, Anordnen ▸, Umwandeln ▸, Meta und Relationen, Annotation, Quelltext, Traceability ▸, Git ▸, Löschen (EDT-020). Bezeichnungen nach DocDir (Fragment, Annotation, Meta, `object.*`, Platzhalter).
- Neues Menü *Dokument* (Alt+D) für dokumentweite Aktionen: Meta des Dokuments, Listenansicht, View-Filter, Namen vereinheitlichen, Als Vorlage speichern, Vorschau, DocDir-HTML-Ansicht, Build, Tastenkürzel.
- Werkzeugleiste von 28 auf 15 Schaltflächen; Einfügen, Fragment, Dokument und Traceability als Menüs.
- Tastenkürzel anpassbar (EDT-019): Einstellung `visualdocdir.editor.keybindings`, Übersicht mit Überschneidungen (Alt+K), Änderungen wirken sofort; neue Standardkürzel u. a. Alt+I (Einfügen), Alt+E (Fragment), Alt+M (Meta), Alt+A (Annotation), Alt+B (Build), Alt+H (DocDir-HTML-Ansicht). Alt+T öffnet jetzt wirklich das Traceability-Menü.
- Korrektur: Beim Überfahren von Links im Editor gingen Links manchmal verloren (der Tooltip veränderte den editierbaren Text); der Tooltip liegt jetzt außerhalb.
- Bestätigt mit DocDirs Pandoc: Referenzdefinitionen direkt nach einem Listenpunkt werden als Text gerendert (Prüfung `refdef-continues` aus 0.12.0). VDDReq und VDDMan nach der Umbenennung (0.13.0) mit DocDir gebaut.

## 0.13.0 – 2026-12-02

Einheitlicher Namensstil (STR-013).

- Neue Elemente (Einfügen, Liste aufteilen) erhalten Verzeichnisnamen im Stil ihres Dokuments: DocDir-Kurzformen (`BgrffUndGrssn`) oder ganze Wörter; ohne erkennbaren Stil die Kurzformen. Bisher entstanden immer ganze Wörter.
- Prüfung `alias-style`: abweichende Namen mit Vorschlag; Schnellkorrektur benennt mit `git mv` um.
- *Namen vereinheitlichen…* im Menü am Dokumentanfang und `vdd restyle <Dokument> [--style short|words] [--apply]` stellen ein ganzes Dokument um.
- VDDMan, VDDReq und die mitgelieferten Vorlagen auf DocDir-Kurzformen umgestellt (URNs und Links unverändert).

## 0.12.0 – 2026-12-01

Phase 4, erster Teil: Traceability.

- Relationsgraph (TRC-001): Relationen eines Elements im UML-Stil, eingehend links, ausgehend rechts, Tiefe 1–6, Richtung, Filter; Klick springt zum Element, auch in andere Dokumente.
- Trace-Matrix (TRC-002): Quell- und Zielbereich (Dokument, Typ), Relationen in beiden Richtungen, nicht abgedeckte Zeilen und Spalten hervorgehoben.
- Verdächtige Relationen (TRC-003): `rev=` veraltet → ⚠ im Graph und in der Matrix; Klick bestätigt und setzt `rev=` auf die aktuelle Revision.
- Auswirkungsanalyse (TRC-004) und Abdeckungsübersicht (TRC-005, z. B. Anforderungen ohne `verify`, verwaiste Elemente).
- Relationszähler je Typ am Element (TRC-007); Klick öffnet den gefilterten Graphen.
- Filter nach Relationstyp, Metadaten-Typ, Elementart, Dokument und View in Graph, Rückwärtsreferenzen und Zielsuche (REF-012).
- Werkzeug ⇄ (Alt+T) und Elementmenü → Traceability.
- Korrektur: Beim Einfügen eines Links am Ende einer Liste oder eines Absatzes fehlte die Leerzeile vor der Referenzdefinition; DocDir hätte den Link nicht aufgelöst. Neue Prüfung `refdef-continues` meldet solche Stellen.

## 0.11.0 – 2026-11-25

Phase 3, Abschluss: Anbindung des DOORS-Imports.

- DOORS-Import einrichten (IMP-001, IMP-002, IMP-005, IMP-006): Eintrag `import.json` unter `imports/<Name>`, Flake-Input `doors-<Name>`, Dokument über DocDirs `import-doors` (`vddImport.doors` in `nix/vdd-import.nix`; deklariert die Namensräume `kdm` und eigener Attribute).
- Import ausführen: Standard ist der Branch `data/doors-<Name>` von DocDirs Gather-Dienst (`git fetch`); optional `gather-doors` im Build-Backend mit Passwort aus dem Secret-Store (`dataserver`, `licenseserver`, `user`, `modules`).
- Anzeige (IMP-004): DOORS-Objekte schreibgeschützt, Kurzname am Rand, „↗ DOORS“ öffnet den `doors://`-Link; HTML-Überschriften werden dargestellt.
- `tools/doors-sample`: kleines Modul im Format von `gather-doors` zum Testen ohne DOORS.
- Getestet über Docker: Abruf aus dem Daten-Branch, Umwandlung und HTML-Build mit DocDir; Jira-Import erneut gegen den Mock.
- `AGENT.md` mit Regeln und Stolperfallen für Agenten, aufgeteilt nach Bereichen.

## 0.10.0 – 2026-11-25

Phase 3, dritter Teil: Jira-Import.

- Jira-Import einrichten (IMP-002, IMP-005): Rahmen-Dokument unter `imports/<Name>`, Eintrag in der `flake.nix` der Collection (Flake-Input `jira-<Name>`, Dokument über `nix/vdd-import.nix` mit DocDirs Jira-Unterstützung), Verbindung in `visualdocdir.import.sources`. Ältere Collections werden beim ersten Import ergänzt.
- Import ausführen (IMP-001): DocDirs `gather-jira` und `import-jira` laufen im Build-Backend; Fortschritt, Protokoll und benannte Fehlerursachen (Anmeldung, Zertifikat, Erreichbarkeit, JQL).
- Zugangsdaten (IMP-002, IMP-003): Benutzer mit Passwort/API-Token oder persönliches Zugriffstoken, Client-Zertifikat mit Passphrase, eigene CA, Proxy. Geheimnisse nur im Secret-Store von VS Code; an DocDir nur als temporäre `netrc`/`.curlrc`, danach gelöscht.
- Ablage (IMP-005): Daten-Branch `data/jira-<Name>` (DocDir-Workflow, Standard), lokales Verzeichnis oder Docker-Volume `vdd-import`; Builds übergeben die Daten mit `--override-input`.
- Anzeige (IMP-004): importierte Vorgänge schreibgeschützt mit Schlüssel, Status und Link „↗ Jira“; Jira-Markup formatiert; Links aus eigenen Dokumenten auf Vorgänge werden aufgelöst.
- `tools/jira-mock`: Jira-REST-API zum Testen ohne Jira (Paging, Basic, Bearer, HTTPS mit Client-Zertifikat).
- Getestet gegen den Mock über Docker: Import mit allen Anmeldearten und Zertifikaten, Ablage im Branch, Build des Jira-Dokuments als HTML (auch nur aus dem Branch).

## 0.9.0 – 2026-11-25

Phase 3, zweiter Teil.

- Offline-Betrieb (ENV-001 bis ENV-003): `tools/offline/make-image.sh` erzeugt ein Docker-Image mit Nix, DocDir und allen Abhängigkeiten für `docker load`; `tools/offline/export-store.sh` einen Binary-Cache für natives Nix; Einstellung `visualdocdir.build.offline`. Getestet: Build eines neuen Dokuments ohne Netz.
- Neue Collections erhalten die `flake.lock` von VisualDocDir (gleiche DocDir- und nixpkgs-Stände).
- `meta.json` im Metadaten-Formular bearbeitbar (Reihenfolge bleibt); Relationseditor für `relations.list`/`relations.json` (STR-005, REF-004).
- YAML-Fragmente (`fragment.yaml`) werden wie normale Elemente geladen, angezeigt und verlinkt, schreibgeschützt (STR-009).
- HTML-Tabellen mit Zeilen- und Spaltenverbund im Tabelleneditor (EDT-006).

## 0.8.0 – 2026-11-25

Phase 3, erster Teil.

- Build-Meldungen am Element (CHK-002): Fehler aus dem Protokoll und DocDir-Build-Annotationen erscheinen in „Probleme“ und über dem Element im Editor; Schemafehler mit Datei und Zeile.
- DocDir-Ansicht (EDT-015): der HTML-Export des letzten Builds neben dem Editor, an das aktuelle Element gescrollt (⧉ oder ⋯ → In DocDir-Ansicht zeigen).
- Gerenderte Diagramme (EDT-008): neben dem Quelltext die Grafik aus dem letzten Build, mit Hinweis auf Änderungen seitdem.
- Neue Ausgaben (PRV-002): Elementliste und Build-Annotationen als CSV/XLSX; die `flake.nix` (eigene und neue Collections) schaltet die DocDir-Stufen `list` und `log-annotations` zu.
- Build-Meldungen kommen nicht mehr blockierend; „Probleme anzeigen“ im Fehlerfall.

## 0.7.2 – 2026-11-25

- Korrektur: „Dokument mit DocDir bauen“ aus dem Kontextmenü startete nicht (die markierten Dateien wurden als Format gedeutet).
- Korrektur: Docker-Builds unter Windows scheiterten an `default.xml.attrs.do` (alle Dateien erschienen ausführbar); nur Skripte mit `#!` bleiben ausführbar.
- Korrektur: Die Feldbeschreibungen in `req`/`tc`-Schemata waren kein gültiges RelaxNG (`##` vor `&`); DocDir lehnte sie ab.
- Die Anforderungsspezifikation verweist nicht mehr auf die DocDir-Handbücher (DD, DDMan), sondern nennt, wo sie liegen und wie man sie baut; die `externalUrns` im Workspace entfallen.
- Echte Builds von VDDMan und VDDReq (HTML) über Docker geprüft.

## 0.7.1 – 2026-11-25

- DocDir-Build: Statusleiste mit laufender Zeit und Ergebnis (✓ öffnet das Ergebnis, ✗ das Protokoll), Hinweise und pulsierender Knopf im Editor, Start-/Endzeit im Protokoll, Meldung mit Dauer.
- Korrektur: Builds unter Windows scheiterten an CRLF-Zeilenenden im DocDir-Submodule (`$'\r': command not found`); die Build-Kopie wird jetzt auf LF umgestellt. DocDir kommt standardmäßig aus dem in `flake.lock` festgelegten Stand (derselbe Commit wie das Submodule); die Submodule-Variante ist eine Option für das abgeschottete Netz.
- VS-Code-Kontextmenüs: alle Befehle gebündelt im Untermenü „VisualDocDir“; Knopf in der Editor-Titelleiste mit eigenem Icon.
- Neues Icon (zugeschnitten).
- Spezifikation: Navigation durch Kommentare vorgemerkt (SN-33, EDT-018).

## 0.7.0 – 2026-11-25

- Build-Knopf: **▶ Build** in der Werkzeugleiste, Befehl „Dokument mit DocDir bauen…“ und Ordner-Kontextmenü bauen HTML, HTML (eine Datei), PDF oder Volltext-XML über lokales Nix oder Nix im Docker-Container; Fortschritt, Protokoll, Abbruch und Öffnen des Ergebnisses (PRV-002, SN-32). Gebaut wird der Arbeitsstand inkl. nicht committeter Dateien; DocDir kommt aus dem Submodule.
- Ein Build des Volltext-XML liefert die Revisionen für die `rev=`-Prüfung.
- Kontextmenü: Untermenüs („Element einfügen“, „Umwandeln“, „Kopieren / verschieben“) klappen neben dem Eintrag auf, das Menü bleibt offen; Bedienung auch per Maus-Hover und Pfeiltasten.

## 0.6.0 – 2026-11-25

Abschluss von Phase 2 (visueller Editor in VS Code).

- Elemente einfügen: Diagramme (PlantUML, Graphviz, ditaa, Pikchr) mit Quelltextbearbeitung im Editor, Tabellen mit Tabelleneditor, DocDir-Platzhalter (Abkürzungen, Glossar, Definitionen, anzuwendende/referenzierte Dokumente, Trace-Tabellen) mit voraussichtlichem Inhalt, Kommentare als Annotationen.
- Tabellen- und Listenwandlung: Tabellen und Listen in nachverfolgbare Elemente teilen und zurückführen; Links folgen.
- Text teilen und zusammenführen mit Abstammungsprotokoll (`.vdd/lineage.jsonl`), optionaler Relation `split-from` und Schnellkorrektur „Auf Nachfolger umhängen“.
- Kopieren, Duplizieren und Verschieben – auch in andere Dokumente; Gliederung mit Drag and Drop (Strg = kopieren) und Tastatur; Gliederung optional mit allen Elementen.
- Metadaten-Formular aus den Schemata inkl. `type.txt`/`class.list` und „Schema einbinden“; Listenansicht (z. B. Anforderungen mit Status und Priorität).
- Views: Anzeige am Rand und Filter; Referenz-Fragmente zeigen den eingebundenen Inhalt.
- Git: neue/geänderte Elemente markiert, Verlauf mit Abstammung, Vergleich mit Commits.
- Vorschau ohne Nix (Alt+P) mit Verzeichnissen und Platzhaltern, Export als HTML.
- Neue Dokumente aus Vorlagen (Anforderungs-, Schnittstellen-, Testspezifikation, Technische Notiz, leer), neue Collections mit gepflegter `flake.nix`, eigene Vorlagen speichern.
- Schema-Dokumente `doc/VDDSchema*` aus den Schemadateien (`vdd schema-doc`), im Handbuch als Anhang verlinkt (neue Anforderung SCH-007).
- Schnellkorrektur für doppelte Aliase (Umbenennen per `git mv`); Relationstypen-Auswahl aus DocDir- und Projekttypen.
- VS-Code-Befehle und -Einstellungen auf Deutsch und Englisch.
- Korrektur: Rückgängig stellt überschriebene und einzeln gelöschte Dateien wieder her.

## 0.5.0 – 2026-11-24

- Navigationsleiste im visuellen Editor: Gliederung mit Nummern, auf-/zuklappbar, Sprung per Klick, aktueller Abschnitt hervorgehoben; ein-/ausblenden mit Alt+N.
- Suche über alle Dokumente in der Navigationsleiste (Strg+F) – dieselbe Suche wie bei Link- und Löschzielen; Treffer in anderen Dokumenten öffnen deren Editor an der Fundstelle.
- Werkzeugleiste mit allen Befehlen; Tooltips nennen die Tastenkürzel, aktive Formatierungen sind hervorgehoben.
- App-Icon (`assets/icon/`), als Icon der Extension und des Editor-Tabs.
- Spezifikation: SN-30, EDT-016, EDT-017.

## 0.4.0 – 2026-11-24

- Strukturänderungen rückgängig machen: Strg+Z (nach der Text-Historie) oder „Rückgängig“ im Hinweis; stellt auch Gelöschtes und Umbenanntes wieder her.
- Quelltext pro Element umschalten (⋯ → Quelltext bearbeiten / Visuell bearbeiten); bei HTML, CSV und Diagrammen öffnet sich die Quelldatei.
- Link einfügen mit Strg+K: Zielsuche über alle Dokumente mit Filtern, optionaler Relationstyp, Referenzdefinition wird ergänzt.
- Fortlaufende IDs: Einfügen wird bei erschöpfter Stellenzahl abgelehnt, „IDs erweitern“ benennt die Ebene mit `git mv` um; gemischte Stellenzahlen werden gemeldet.
- Fehlermeldungen der Strukturoperationen auf Deutsch.

## 0.3.0 – 2026-11-24

- Visueller Editor: Klick auf `⇠ n` listet, wer auf ein Element verweist, und springt zur Quelle.
- Umbenennen und Verschieben mit `git mv`, damit Git die Änderung als Umbenennung erfasst.
- Benutzerhandbuch `doc/VDDMan` als DocDir-Dokument; `vdd export-md` exportiert DocDir-Dokumente nach Markdown, die README der Extension wird daraus erzeugt (Test prüft Aktualität).
- Markdown-Export zeigt IDs (`STR-001`) mit Anker, Links innerhalb eines Dokuments werden zu Ankern.
- Korrektur: Auf Ebenen mit gemischten Namen (`00_Intro` + `SN-01!` …) entscheidet die Mehrheit über das Namensschema neuer Elemente.

## 0.2.0 – 2026-11-24

### Visueller Editor (VS Code)
- Artikel als fortlaufendes Dokument bearbeiten; Randmarken mit Nummer, Alias und eingehenden Links.
- Sprechende Namen statt UUIDs für Links und Referenzdefinitionen; Strg+Klick folgt Links.
- Unveränderte Inhalte werden byte-identisch zurückgeschrieben; nicht darstellbare Markdown-Konstrukte bleiben als Quelltextblöcke editierbar.
- Strukturoperationen über das Fragment-Menü (⋯) und Tastenkürzel:
  Abschnitt/Text/Unterabschnitt einfügen (Strg+Enter, Strg+Umschalt+Enter),
  Bilder einfügen (Datei oder Zwischenablage, mit Beschriftung als Abbildung),
  verschieben (Alt+↑/↓), ein-/ausrücken (Alt+→/←), löschen.
- Löschen referenzierter Elemente mit Dialog: je Link Aktualisieren/Brechen/Entfernen, Zielsuche, Vorschau; gelöschte Verzeichnisse landen im Papierkorb; Eintrag im Abstammungsprotokoll `.vdd/lineage.jsonl`.
- Neue Fragmente erhalten automatisch `name.txt`, `meta.yaml`, Verzeichnisnamen mit Sortierpräfix bzw. fortlaufender ID (z. B. `STR-011!`) und alle Dateien als UTF-8 mit LF.

### Language Server
- Pinned Revisions (`rev=`) gegen den letzten DocDir-Build, implizite Links über `shortName`, Submodule und zusätzliche Wurzeln zur Linkauflösung, Merge-Prüfung.
- Anfragen für das Dokumentmodell und Strukturoperationen (`vdd/document`, `vdd/planInsert`, `vdd/planMove`, `vdd/deleteImpact`, `vdd/planDelete`, `vdd/searchFragments`).

## 0.1.0 – 2026-11-24

- Rust-Kern: verlustfreies WorkingDir-Modell, Index, DocDir-kompatible Prüfungen, Metadaten-Schemata (`req`, `tc`, DocDir).
- Language Server: Diagnosen, Hover, Gehe zu, Rückwärtsreferenzen, Link-Vervollständigung, Inlay-Hints, Fragmentsuche mit Filtern, Schnellkorrekturen.
- VS-Code-Extension als Client; Anforderungsspezifikation `doc/VDDReq` als DocDir-Dokument.
