Die Einstellungen – Sprache, Darstellung (`theme`: `system`, `light` oder `dark`), eigene Tastenkürzel (`keybindings`), die Anordnung der Bereiche im visuellen Editor (`layout`), zuletzt geöffnete Ordner, Build (`build`), Importquellen (`imports`), der Offline-Modus (`offline`, siehe „Offline-Betrieb“), persönliche Konfigurationsordner (`configDirs`) und optional der Pfad des Browsers (`browser`) – stehen in `%APPDATA%\VisualDocDir\settings.json` (Linux: `~/.config/visualdocdir`).

**Heller und dunkler Modus.** Der Umschalter „Hell / Dunkel / System“ steht auf jeder Seite oben rechts: auf der Startseite, bei den Importen und im Build-Protokoll sowie in der Leiste des visuellen Editors und des Quelltext-Editors. Sie gilt sofort in allen offenen Fenstern und bleibt gespeichert; „System“ (Vorgabe) folgt dem Betriebssystem. Bilder und Diagramme behalten im dunklen Modus einen weißen Hintergrund. HTML-Export, Ausdruck und die mit DocDir gebaute Ansicht bleiben, wie sie sind.

**Programm-Protokoll.** VisualDocDir führt im Hintergrund Programme wie Git aus. Die Leiste des visuellen Editors, bei Vergleich und Vorschau die Zeile am unteren Rand, zeigt das zuletzt ausgeführte Programm und daneben, ob seit dem Start etwas das Netz nutzen konnte:

- „Programme: nur lokal“ – alle Programme arbeiten auf diesem Rechner; „abgelehnt“ zählt Befehle, die der Offline-Modus verhindert hat.
- „Programme: Netz möglich“ – ohne Offline-Modus lief ein Build mit Nix oder Docker, der etwas herunterladen darf.
- „Programme: 2× Netz“ – so viele Programme sprechen andere Rechner an, etwa ein Import oder eine geöffnete Webseite.

Ein Klick darauf oder „Programm-Protokoll“ unten auf der Startseite öffnet die letzten 500 Aufrufe in einem eigenen Fenster: Zeit, Befehlszeile, Netz, Dauer und bei Fehlern Exit-Code und Meldung; der Ordner steht im Tooltip der Befehlszeile. Gespeichert wird nichts, Zugangsdaten sind ausgeblendet. Die Angabe zum Netz beruht auf dem Befehl, der Datenverkehr wird nicht gemessen. Ein Exit-Code ist nicht immer ein Fehler: Git beantwortet damit auch Fragen, etwa ob es einen Branch gibt.
