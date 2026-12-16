Das Schema stammt unverändert aus DocDir und wird von VisualDocDir mitgeliefert.
Präfix `kdm`, Namensraum `http://docdir.esg-gmbh.de/kdm`, Datei `schemas/docdir/kdm.meta.item.rnc`.

Einbinden in ein Dokument (Schnellkorrektur in `meta.yaml` oder von Hand):

- in `default.xml.attrs.do` der Dokumentwurzel: `echo 'xmlns:kdm="http://docdir.esg-gmbh.de/kdm"'`
- im Nix-Build des Dokuments: `schemas = [ ./schemas/docdir/kdm.meta.item.rnc ];`

Im visuellen Editor bietet das Metadaten-Formular (⋯ → Metadaten…) die Felder mit ihren Werten an.
