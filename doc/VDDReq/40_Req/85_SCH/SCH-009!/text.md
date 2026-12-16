Fragmenttypen müssen frei konfigurierbar sein, ohne fest eingebaute Typtabelle: Ein Fragmenttyp ist ein Ordner mit `type.json` (`name`, `description`, `kind` = `section` oder `text`, `ask` = abzufragende Metadatenfelder), optional `meta.yaml` mit Vorgaben für die DocDir-Metadaten (z. B. `type`), Inhaltsdateien und Unterfragmenten.
Beim Anlegen werden `{{title}}`, `{{alias}}` und `{{date}}` ersetzt, die eingegebenen Felder haben Vorrang vor den Vorgaben, und jedes neue Fragment bekommt eine eigene URN; Typen enthalten kein `name.txt`.
Ein bestehendes Fragment lässt sich als Fragmenttyp des Projekts speichern (`.vdd/types`).
Das Metadaten-Formular schlägt für das Feld `type` die Werte der Fragmenttypen und des Arbeitsbereichs vor und leitet daraus das passende Schema ab.
Mitgeliefert werden Beispieltypen für Anforderung, Testfall und Kapitel mit Einleitung.
