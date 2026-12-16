VisualDocDir holt Jira-Vorgänge mit DocDirs eigenem Werkzeug `gather-jira` über das Build-Backend (Nix im Docker-Container oder natives Nix) und macht daraus ein DocDir-Dokument der Collection. Unterstützt werden selbst betriebene Jira-Instanzen (Server, Data Center) über die REST-API v2.

**Jira einrichten:** Befehl *VisualDocDir: Import einrichten (Jira, DOORS)…*, Auswahl „Jira“ (auch im Kontextmenü eines Ordners unter „VisualDocDir“). Abgefragt werden Name des Import-Dokuments, Titel, Server-URL, JQL-Abfrage, Anmeldung und Ablageort. VisualDocDir legt dann an:

- den Rahmen des Dokuments unter `imports/<Name>` (Titel, Link zur Abfrage); DocDir füllt ihn beim Bauen mit den Vorgängen,
- den Eintrag in der `flake.nix` der Collection (Daten als Flake-Input `jira-<Name>` und das Dokument `<Name>`) sowie `nix/vdd-import.nix`,
- die Verbindung in der Einstellung `visualdocdir.import.sources`.

**Anmeldung:** Benutzer mit Passwort oder API-Token (HTTP Basic) oder persönliches Zugriffstoken (Bearer). Passwort, Token und die Passphrase eines Client-Schlüssels liegen nur im Secret-Store von VS Code, nie in Einstellungen oder im Repository. Für den Abruf schreibt VisualDocDir sie in eine temporäre `netrc`- bzw. `.curlrc`-Datei in einem privaten Verzeichnis, das danach in jedem Fall gelöscht wird. Ändern: *Zugangsdaten für Import setzen…*, löschen: *Zugangsdaten für Import löschen…*.

**Zertifikate und Proxy** werden in `visualdocdir.import.sources` ergänzt:

| Feld | Bedeutung |
| --- | --- |
| `name`, `kind` | Name des Import-Dokuments, `jira` |
| `url`, `jql` | Server (ohne `/rest/api/2`) und Abfrage |
| `auth`, `user` | `password`, `token` oder `none`; Benutzer für `password` |
| `caFile` | PEM-Datei mit eigenen CA-Zertifikaten |
| `clientCert`, `clientKey` | Client-Zertifikat und Schlüssel (PEM) |
| `proxy`, `noProxy` | Proxy und Ausnahmen |

Dateien sind relativ zur Collection oder absolut angegeben. Die Proxy-Variablen der Umgebung (`HTTPS_PROXY` usw.) werden ebenfalls übergeben.

**Importieren:** *VisualDocDir: Import ausführen*. Der Fortschritt (Vorgänge x–y von n) erscheint als Meldung, das Protokoll in der Ausgabe „VisualDocDir Import“. Typische Fehler (Anmeldung, Zertifikat, Erreichbarkeit, JQL) werden benannt. Schlägt ein Import fehl, bleiben die Daten des letzten Imports erhalten.

**Ablage** (Standard: DocDir-Workflow):

- *Daten-Branch:* Die Daten werden als nächster Commit des Branches `data/jira-<Name>` gespeichert, ohne Arbeitsverzeichnis und Index zu berühren. Damit andere und der CI-Build sie bekommen, den Branch pushen.
- *Lokales Verzeichnis:* `.vdd/import/<Name>/data` in der Collection, nicht versioniert.
- *Docker-Volume:* Volume `vdd-import` des Build-Backends.

Beim Bauen übergibt VisualDocDir die Daten mit `--override-input` an Nix, aus der lokalen Kopie, dem Daten-Branch oder dem Volume. Fehlen sie, bauen die übrigen Dokumente der Collection trotzdem.

**Anzeige:** Die importierten Projekte erscheinen in der Dokumentauswahl als „importiert, schreibgeschützt“. Vorgänge zeigen Schlüssel und Status am Rand und „↗ Jira“ als Link auf den Vorgang; Beschreibungen und Kommentare in Jira-Markup werden formatiert angezeigt. Bearbeiten ist nicht möglich, der nächste Import ersetzt den Inhalt. Eigene Dokumente können auf Vorgänge verlinken (`dd:urn:jira:issue:<id>`); diese Links werden aufgelöst und mit dem Vorgangstitel angezeigt.

**Testen ohne Jira:** `node tools/jira-mock/server.mjs` startet eine kleine Jira-REST-API mit Beispielvorgängen (Anmeldung `tester`/`secret` oder Token `token-123`, optional HTTPS mit Client-Zertifikat); aus dem Docker-Container ist sie als `http://host.docker.internal:8089` erreichbar.

**DOORS:** Die Synchronisation mit DOORS ist Sache von DocDir: Sein Gather-Dienst (`gather-doors`) exportiert die Module regelmäßig und pusht sie in einen Branch `data/doors-<Name>`. VisualDocDir bindet diese Daten an.

- *Einrichten:* *Import einrichten (Jira, DOORS)…*, Auswahl „DOORS“. Abgefragt werden der Name, das Verzeichnis des Moduls in den Daten (in der Regel die Modul-ID) und der Ablageort. In die `flake.nix` kommen der Flake-Input `doors-<Name>` und das Dokument; DocDirs `import-doors` erzeugt daraus beim Bauen das ganze Dokument.
- *Importieren:* *Import ausführen* holt den Branch vom Remote (`git fetch`, Standard `origin`, einstellbar über `remote`) und wandelt das Modul für die Anzeige mit DocDir um. Gibt es kein Remote, wird ein lokaler Branch dieses Namens verwendet.
- *gather-doors hier ausführen:* Mit `dataserver`, `licenseserver`, `user` und `modules` (je `<Modul-ID>,/<Projekt>,<Modulname>`) in `visualdocdir.import.sources` ruft VisualDocDir `gather-doors` selbst im Build-Backend auf; das Passwort liegt im Secret-Store und wird nur als temporäre Datei übergeben. Das setzt DocDirs DOORS-Client (`wine-doors`, aus dem DOORS-Installer) im Nix-Store voraus.
- *Anzeige:* wie bei Jira schreibgeschützt; „↗ DOORS“ öffnet das Objekt über seinen `doors://`-Link im DOORS-Client.

Zum Ausprobieren ohne DOORS erzeugt `node tools/doors-sample/make-sample.mjs <Verzeichnis>` ein kleines Modul im Format von `gather-doors`.
