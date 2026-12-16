Das Schema ist Teil von VisualDocDir.
Präfix `tc`, Namensraum `urn:visualdocdir:schema:testcase`, Datei `schemas/tc.meta.item.rnc`.

Einbinden in ein Dokument (Schnellkorrektur in `meta.yaml` oder von Hand):

- in `default.xml.attrs.do` der Dokumentwurzel: `echo 'xmlns:tc="urn:visualdocdir:schema:testcase"'`
- im Nix-Build des Dokuments: `schemas = [ ./schemas/tc.meta.item.rnc ];`

Im visuellen Editor bietet das Metadaten-Formular (⋯ → Metadaten…) die Felder mit ihren Werten an.
