Das Schema ist Teil von VisualDocDir.
Präfix `req`, Namensraum `urn:visualdocdir:schema:requirement`, Datei `schemas/req.meta.item.rnc`.

Einbinden in ein Dokument (Schnellkorrektur in `meta.yaml` oder von Hand):

- in `default.xml.attrs.do` der Dokumentwurzel: `echo 'xmlns:req="urn:visualdocdir:schema:requirement"'`
- im Nix-Build des Dokuments: `schemas = [ ./schemas/req.meta.item.rnc ];`

Im visuellen Editor bietet das Metadaten-Formular (⋯ → Metadaten…) die Felder mit ihren Werten an.
