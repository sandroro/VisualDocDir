Ohne VS Code bietet die Standalone-Anwendung `vdd-app` denselben visuellen Editor: Kern und Language Server laufen im Programm selbst. Das Fenster ist ein eigenes Programmfenster (Tauri mit WebView2); Ausgaben ohne Tauri öffnen den Editor in Microsoft Edge oder Chromium im App-Modus mit eigenem Profil – ohne Adressleiste und getrennt vom eigenen Browser.

Wie man im visuellen Editor schreibt, Elemente anordnet, verlinkt und prüft, beschreibt das Handbuch `VDDMan` (die `README.md` der VS-Code-Extension); es gilt hier ebenso. Dieses Handbuch behandelt, was nur die Anwendung betrifft.

> Dieses Handbuch ist ein DocDir-Dokument (`doc/VDDManApp`); die `README.md` in `crates/vdd-app` wird daraus mit `vdd export-md` erzeugt.
