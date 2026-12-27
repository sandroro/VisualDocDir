<!-- Generated from the DocDir document doc/VDDManApp by `vdd export-md` – edit the document, not this file. -->

# VisualDocDir – Standalone-Anwendung

Ohne VS Code bietet die Standalone-Anwendung `vdd-app` denselben visuellen Editor: Kern und Language Server laufen im Programm selbst. Das Fenster ist ein eigenes Programmfenster (Tauri mit WebView2); Ausgaben ohne Tauri öffnen den Editor in Microsoft Edge oder Chromium im App-Modus mit eigenem Profil – ohne Adressleiste und getrennt vom eigenen Browser.

Wie man im visuellen Editor schreibt, Elemente anordnet, verlinkt und prüft, beschreibt das Handbuch `VDDMan` (die `README.md` der VS-Code-Extension); es gilt hier ebenso. Dieses Handbuch behandelt, was nur die Anwendung betrifft.

> Dieses Handbuch ist ein DocDir-Dokument (`doc/VDDManApp`); die `README.md` in `crates/vdd-app` wird daraus mit `vdd export-md` erzeugt.

## Installation

Jede Version steht unter **GitHub Releases** des Projekts zum Download bereit:

| Datei | Inhalt |
| --- | --- |
| `VisualDocDir-<Version>-windows-x64.zip` | Anwendung für Windows, mit Language Server und Vim-/Neovim-Konfigurationen |
| `VisualDocDir-<Version>-linux-x64.tar.gz` | Anwendung für Linux (x86_64, WebKitGTK 4.1), mit Language Server, `vdd` und Vim-/Neovim-Konfigurationen |
| `THIRD_PARTY_LICENSES.txt` | Lizenzen der mitgelieferten Fremdkomponenten |
| `SHA256SUMS.txt` | SHA-256-Prüfsummen aller Dateien |

**Windows.** Das fertige Paket `VisualDocDir-<Version>-windows-x64.zip` entpacken und `VisualDocDir.exe` starten. Neben dem Programm liegen `WebView2Loader.dll`, der Ordner `media` (Editor) und `templates` (Vorlagen); im Quellbaum findet die Anwendung beides unter `editors/vscode`. Das Paket entsteht mit `tools/app-package/package.sh`; ohne Installation von Rust, Node.js und MinGW baut es `nix build .#visualdocdir-windows` im Quellbaum nach `result` (unsigniert), unter Windows über Docker. Zur Laufzeit wird nichts heruntergeladen; nötig sind nur die WebView2-Laufzeit (Teil von Windows 10/11) und für Build und Importe Docker oder Nix.

**Linux.** Jedes Release enthält `VisualDocDir-<Version>-linux-x64.tar.gz`, aufgebaut wie ein Installationspräfix (`bin/`, `share/`): `tar -xzf VisualDocDir-<Version>-linux-x64.tar.gz -C ~/.local --strip-components=1` installiert es für den eigenen Benutzer, danach startet `visualdocdir <Ordner>` oder der Desktop-Eintrag die Anwendung. Sie benötigt WebKitGTK 4.1 (Debian/Ubuntu: `libwebkit2gtk-4.1-0`, Fedora: `webkit2gtk4.1`) und läuft auf Distributionen mit glibc 2.35 oder neuer. Alternativ baut Nix die Anwendung aus dem Quellbaum: `nix build .#visualdocdir` (im Repository) erzeugt `result/bin/visualdocdir` mit eigenem Programmfenster (Tauri mit WebKitGTK), dazu den Language Server `vdd-lsp`, das Kommandozeilenwerkzeug `vdd`, Editor, Vorlagen, die Vim-/Neovim-Konfigurationen (`share/visualdocdir/vim`) und einen Desktop-Eintrag. `nix run . -- <Ordner>` startet sie direkt; dauerhaft installieren lässt sie sich mit `nix profile install .#visualdocdir` oder in einer NixOS- bzw. Home-Manager-Konfiguration über das Flake des Repositorys und dessen Modul `modules.nixos.visualdocdir` bzw. `modules.homeManager.visualdocdir`. `nix build .#visualdocdir-browser` baut die Variante ohne Tauri, die den Editor in Chromium oder Edge öffnet. Abhängigkeiten kommen nur aus den Lock-Dateien des Quellbaums (Cargo, npm, Nix).

**macOS.** Ein fertiges Paket gibt es nicht; gebaut wird aus dem Quellbaum. macOS ist nicht getestet.

## Start und Startseite

Start mit einem Ordner:

```
VisualDocDir.exe D:\Projekte\Bremsassistent
```

Ohne Ordner zeigt die Startseite die zuletzt geöffneten Ordner, die Collections darunter und ein Feld für einen Pfad; „Durchsuchen…“ öffnet den Ordnerdialog des Systems. Die Startseite listet die Dokumente des Ordners, auch importierte (schreibgeschützt); ein Klick öffnet den Editor, Links auf andere Dokumente öffnen ein weiteres Fenster. Über „Neue Collection …“ entsteht eine Collection (Ordner mit einer von VisualDocDir gepflegten `flake.nix`; für Importe mit Daten-Branch ein Git-Repository), über „Neues Dokument …“ ein Dokument aus einer der mitgelieferten Vorlagen – mit Titel, vorgeschlagenem Verzeichnisnamen in DocDir-Kurzform und frischen UUIDs, genau wie in VS Code.

Wie in VS Code werden Texte beim Verlassen eines Elements gespeichert (UTF-8, LF), Strukturänderungen lassen sich rückgängig machen, Umbenennungen laufen über `git mv`, und Git-Status, Verlauf und Traceability stehen zur Verfügung.

Optionen: `--lang de|en`, `--port N`, `--no-window` (nur Server; die Adresse steht in der Standardausgabe), `--idle-exit SEKUNDEN`, `--offline` (Offline-Modus, siehe „Offline-Betrieb“).

## Mit DocDir bauen

„Build“ in der Werkzeugleiste startet den DocDir-Build des Dokuments (HTML, eine HTML-Seite, PDF, Gesamtpaket, Liste) über Nix oder – ohne Nix – über Docker. Gebaut wird eine Kopie des Arbeitsbaums mit LF-Zeilenenden, Import-Eingaben werden wie in VS Code übergeben. Der Fortschritt steht in der Statuszeile; Meldungen erscheinen als Diagnosen an den Elementen, die vollständige Ausgabe unter „Build-Protokoll“ (dort lässt sich der Build auch abbrechen). „DocDir-HTML-Ansicht“ zeigt das gebaute HTML in einem eigenen Fenster und springt zum gewählten Element; fehlt es, wird es zuerst gebaut. Die Einstellungen stehen unter `build` in der Einstellungsdatei (`backend`: `auto`, `nix` oder `docker`, `dockerImage`, `nixStoreVolume`, `attribute`, `extraArgs`, `offline`).

**Docker-Image.** Im Offline-Modus (Vorgabe) wird das DocDir-Image empfohlen: Es enthält Nix, DocDir und alle Werkzeuge. Einmal mit Netz holen, danach baut VisualDocDir damit ohne Netz und ohne weitere Einstellung:

```sh
docker pull ghcr.io/sandroro/docdir:v1.2.0
```

Die Vorgabe `dockerImage: auto` nimmt dieses Image, wenn es lokal vorhanden ist und die Collection damit baubar ist: `flake.lock` nennt denselben DocDir-Stand, und die `flake.nix` hat außer DocDir, nixpkgs und Importen keine weiteren Eingänge – oder das Dokument steht in einer `docdir.toml`. Sonst gilt `nixos/nix` mit dem Store-Volume `vdd-nix`; dieses Image lädt DocDir und die Werkzeuge beim ersten Build aus dem Netz. Ein anderes Image steht mit seinem Namen in `dockerImage` (`nixos/nix:latest` erzwingt das Nix-Image). Welches verwendet wird, steht im Build-Protokoll. Jira- und DOORS-Importe laufen weiterhin mit `nixos/nix` und Netz.

## Importe (Jira, DOORS)

Die Seite „Jira- und DOORS-Importe …“ der Startseite richtet Importquellen ein und ruft sie ab – mit denselben DocDir-Werkzeugen (`gather-jira`, `import-jira`, `import-doors`) wie die VS-Code-Extension. Zugangsdaten (Passwort, Token, Passphrase eines Client-Schlüssels) liegen nicht in den Einstellungen, sondern im Schlüsselspeicher des Betriebssystems: unter Windows mit DPAPI verschlüsselt im Benutzerprofil, unter Linux im Secret Service (`secret-tool`), unter macOS im Schlüsselbund. An die Werkzeuge gehen sie nur als temporäre Dateien, die nach jedem Lauf gelöscht werden; im Protokoll sind sie maskiert. „Zugangsdaten löschen“ entfernt sie wieder.

## Quelltext-Editor

Fragmentdateien (`text.md`, `meta.yaml`, `relations.list`, Diagrammquellen) und andere Textdateien der Collection – etwa Quellcode mit `dd:`-Links – öffnet die Anwendung in einem eigenen Quelltext-Editor: Syntaxhervorhebung, Anzeigenamen hinter Links, Diagnosen mit Wellenlinie und Markierung am Rand, Vervollständigung (nach `dd:` oder mit Strg+Leertaste), Beschreibung des Ziels an der Schreibmarke und Sprung zum Ziel mit F12 oder Strg+Klick – alles vom Language Server. Reiter wechseln zwischen den Dateien eines Fragments, „Visuelle Ansicht“ führt zurück in den Editor; Strg+S speichert. Strg+F öffnet Suchen und Ersetzen (auch mit regulären Ausdrücken), F8 springt zur nächsten Diagnose. Weitere Schreibmarken setzen Alt+Klick, Strg+Alt+Pfeil hoch/runter und Strg+D (nächstes Vorkommen der Auswahl); Umschalt+Alt+Ziehen wählt spaltenweise. Der Editor beruht auf CodeMirror. Ungespeicherte Änderungen werden beim Schließen nachgefragt.

Tippt man in einem Kommentar `dd:`, öffnet der Quelltext-Editor die Vervollständigung über alle Elemente der Collection, die beim Weitertippen filtert.

![Traceability im Quellcode: dd:-Link im Kommentar mit Vervollständigung, Anzeigename und Code-Stelle am Element (Standalone-Anwendung)](../../editors/vscode/images/features/code.gif)

*Abbildung 1: Traceability im Quellcode: dd:-Link im Kommentar mit Vervollständigung, Anzeigename und Code-Stelle am Element (Standalone-Anwendung)*

## Einstellungen

Die Einstellungen – Sprache, Darstellung (`theme`: `system`, `light` oder `dark`), eigene Tastenkürzel (`keybindings`), die Anordnung der Bereiche im visuellen Editor (`layout`), zuletzt geöffnete Ordner, Build (`build`), Importquellen (`imports`), der Offline-Modus (`offline`, siehe „Offline-Betrieb“), persönliche Konfigurationsordner (`configDirs`) und optional der Pfad des Browsers (`browser`) – stehen in `%APPDATA%\VisualDocDir\settings.json` (Linux: `~/.config/visualdocdir`).

**Heller und dunkler Modus.** Der Umschalter „Hell / Dunkel / System“ steht auf jeder Seite oben rechts: auf der Startseite, bei den Importen und im Build-Protokoll sowie in der Leiste des visuellen Editors und des Quelltext-Editors. Sie gilt sofort in allen offenen Fenstern und bleibt gespeichert; „System“ (Vorgabe) folgt dem Betriebssystem. Bilder und Diagramme behalten im dunklen Modus einen weißen Hintergrund. HTML-Export, Ausdruck und die mit DocDir gebaute Ansicht bleiben, wie sie sind.

**Programm-Protokoll.** VisualDocDir führt im Hintergrund Programme wie Git aus. Die Leiste des visuellen Editors, bei Vergleich und Vorschau die Zeile am unteren Rand, zeigt das zuletzt ausgeführte Programm und daneben, ob seit dem Start etwas das Netz nutzen konnte:

- „Programme: nur lokal“ – alle Programme arbeiten auf diesem Rechner; „abgelehnt“ zählt Befehle, die der Offline-Modus verhindert hat.
- „Programme: Netz möglich“ – ohne Offline-Modus lief ein Build mit Nix oder Docker, der etwas herunterladen darf.
- „Programme: 2× Netz“ – so viele Programme sprechen andere Rechner an, etwa ein Import oder eine geöffnete Webseite.

Ein Klick darauf oder „Programm-Protokoll“ unten auf der Startseite öffnet die letzten 500 Aufrufe in einem eigenen Fenster: Zeit, Befehlszeile, Netz, Dauer und bei Fehlern Exit-Code und Meldung; der Ordner steht im Tooltip der Befehlszeile. Gespeichert wird nichts, Zugangsdaten sind ausgeblendet. Die Angabe zum Netz beruht auf dem Befehl, der Datenverkehr wird nicht gemessen. Ein Exit-Code ist nicht immer ein Fehler: Git beantwortet damit auch Fragen, etwa ob es einen Branch gibt.

## Sicherheit

Der Editor spricht mit dem Programm über einen Server, der nur auf `127.0.0.1` lauscht. Zugang hat nur das Fenster, das das Programm selbst öffnet (zufälliges Token beim Start, Cookie, Prüfung von Host und Origin); mehrere gleichzeitig gestartete Instanzen stören sich nicht. Das Fenster navigiert nur innerhalb dieses Servers, fremde Links öffnen im Standardbrowser (im Offline-Modus nicht). Ausgeliefert werden nur der Editor, Dateien des geöffneten Ordners und gebaute DocDir-Ansichten (abgeschottet, ohne Zugriff auf den Editor). Das Programm endet mit dem letzten Fenster (im Browser-Modus etwa anderthalb Minuten danach).

## Offline-Betrieb

Der Offline-Modus ist in der Anwendung **standardmäßig an**, denn sie ist für das abgeschottete Netz gedacht. Abschalten mit `"offline": false` in der Einstellungsdatei oder für einen Start mit `--online`; `--offline` erzwingt den Modus. Der erste Build braucht das Offline-Image oder den Binary-Cache – oder einmal einen Start mit `--online`. Was im Offline-Modus gilt und wie Image und Cache entstehen, beschreibt „Offline-Betrieb“ im Handbuch `VDDMan`.

Ein Klick auf einen Weblink öffnet offline keinen Browser, sondern zeigt die Adresse zum Kopieren.

**Fenster.** WebView2 (Tauri) startet ebenso wie Edge/Chromium ohne Tauri ohne Hintergrunddienste des Browsers: keine Synchronisation, Übersetzung, Komponenten-Updates, Safe-Browsing-Listen, SmartScreen oder Absturzberichte.

**Netz-Isolation unter Linux.** Im Offline-Modus isoliert sich die Anwendung samt ihrem Fenster in einem eigenen Netzwerk-Namespace – beim Linux-Paket WebKitGTK mit allen WebKit-Prozessen, in der Browser-Variante Chromium oder Edge; der Editor erreicht den lokalen Server im selben Namespace. Mit `--no-window` (nur Server, für einen fremden Browser) bleibt sie ohne Isolation, weil der fremde Browser sie sonst nicht erreichen würde.

Importe bleiben trotzdem möglich: Vor dem Wechsel in den Namespace startet die Anwendung einen kleinen Helfer, der draußen bleibt und nur die Importe ausführt, die man selbst startet. Alles andere – Fenster, Server, Builds, Language Server – bleibt im Namespace. Bricht man einen Import ab, beendet der Helfer auch das Programm. Ist die Isolation nicht verfügbar, steht das auf der Startseite.

**Firewall-Regeln unter Windows.** Das Skript `vdd-firewall.ps1` liegt neben `VisualDocDir.exe` und sperrt ausgehende Verbindungen von `VisualDocDir.exe`, `vdd-app.exe` und `vdd-lsp.exe` aus demselben Ordner:

```
powershell -ExecutionPolicy Bypass -File vdd-firewall.ps1
```

Verbindungen zu `127.0.0.1`, also zum eigenen Server der Anwendung, filtert die Windows-Firewall nicht. Das Fenster (WebView2) und der Ersatz über Edge gehören zu Windows bzw. Edge; eine Regel dafür träfe jedes Programm, das sie nutzt. Dort schützen die Content Security Policy, die Regeln des Offline-Modus und die Startschalter des Fensters.

Ein Test (`tools/net-test/run.sh`, in der CI) startet die Anwendung unter `strace`, öffnet Dokumente, Quelltext-Editor und Importseite und schlägt fehl, sobald sie eine andere Adresse als `127.0.0.1` anspricht.

## Lizenz

GPL-3.0-or-later, kompatibel zu DocDir. Die Lizenzen der mitgelieferten Fremdkomponenten stehen in `THIRD_PARTY_LICENSES.txt` im Paket.
