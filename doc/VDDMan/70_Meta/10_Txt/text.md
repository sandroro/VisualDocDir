In `meta.yaml` werden Feldnamen und erlaubte Werte vervollständigt und beim Überfahren erklärt.
Grundlage sind die Schemata von DocDir (`kdm`, `glo`, `bib`), die mitgelieferten Schemata `req` (Anforderungen: Status, Priorität, Verifikation, Kategorie) und `tc` (Testfälle) sowie alle `*.meta.item.rnc` im Arbeitsbereich.

Im visuellen Editor öffnet **⋯ → Meta und Relationen…** (Alt+M) ein Formular, das aus den Schemata erzeugt wird. Felder und Werte tragen lesbare Namen („Priorität: Muss“ statt `req:priority: must`); der Schlüssel und die Beschreibung aus dem Schema stehen im Tooltip des Feldnamens.

- **Gruppen:** Zuerst das Schema, das zum Typ des Elements gehört (Anforderung → `req`, Testfall → `tc`), und jedes Schema, in dem schon ein Wert steht; darunter **Allgemein** mit Kurztitel, Typ und Datum. Weitere DocDir-Felder (Autor, Herausgeber, Kurzname, Views, Sprache, Klassifikation) erscheinen, sobald sie einen Wert haben, oder über **+ Feld hinzufügen**.
- **Eingaben:** Wenige kurze Werte sind Umschalter (ein zweiter Klick auf den gewählten Wert leert das Feld), längere Aufzählungen Auswahllisten mit „nicht festgelegt“; Views werden angekreuzt.
- **Relationen:** eigene Relationen mit Typ und Anzeigename des Ziels, zum Hinzufügen und Entfernen; darunter die eingehenden Relationen anderer Elemente (nur Anzeige).
- **Erweitert:** Elementart (`type.txt`) und Klassen (`class.list`), die Felder weiterer Schemata des Dokuments und noch nicht eingebundene Schemata, die sich mit einem Klick einbinden lassen; „Schema anzeigen“ öffnet die Beschreibung des Schemas.

Gespeichert wird mit **Speichern** oder Strg+Enter, und zwar nur, was sich geändert hat. Das Formular bearbeitet auch `meta.json` (die Reihenfolge der Felder bleibt erhalten) und die Relationen des Elements (`relations.list` bzw. `relations.json`).
