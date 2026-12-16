Das Schema stammt unverändert aus DocDir und wird von VisualDocDir mitgeliefert.
Präfix `glo`, Namensraum `http://docdir.esg-gmbh.de/glossary`, Datei `schemas/docdir/glo.meta.item.rnc`.

Einbinden in ein Dokument (Schnellkorrektur in `meta.yaml` oder von Hand):

- in `default.xml.attrs.do` der Dokumentwurzel: `echo 'xmlns:glo="http://docdir.esg-gmbh.de/glossary"'`
- im Nix-Build des Dokuments: `schemas = [ ./schemas/docdir/glo.meta.item.rnc ];`

Im visuellen Editor bietet das Metadaten-Formular (⋯ → Metadaten…) die Felder mit ihren Werten an.
