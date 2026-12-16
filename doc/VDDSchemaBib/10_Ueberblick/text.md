Das Schema stammt unverändert aus DocDir und wird von VisualDocDir mitgeliefert.
Präfix `bib`, Namensraum `http://docdir.esg-gmbh.de/bibliography`, Datei `schemas/docdir/bib.meta.item.rnc`.

Einbinden in ein Dokument (Schnellkorrektur in `meta.yaml` oder von Hand):

- in `default.xml.attrs.do` der Dokumentwurzel: `echo 'xmlns:bib="http://docdir.esg-gmbh.de/bibliography"'`
- im Nix-Build des Dokuments: `schemas = [ ./schemas/docdir/bib.meta.item.rnc ];`

Im visuellen Editor bietet das Metadaten-Formular (⋯ → Metadaten…) die Felder mit ihren Werten an.
