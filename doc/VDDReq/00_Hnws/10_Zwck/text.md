Dieses Dokument sammelt die Anforderungen an *VisualDocDir*, eine Sammlung von Editor-Plugins (VS Code, JetBrains RustRover, Vim/Neovim) sowie einer optionalen Standalone-Anwendung, die das Erstellen und Pflegen von DocDir-Dokumenten so einfach wie in einer Textverarbeitung macht.

Das Dokument ist selbst ein DocDir-Dokument (WorkingDir) und dient damit gleichzeitig als erster Testfall für VisualDocDir.

Anforderungen sind als eigene Fragmente mit eindeutigem Alias (z. B. `STR-001`) angelegt.
Jede Anforderung ist über Relationen vom Typ `refine` mit den Stakeholder-Aussagen in [][SN] verknüpft, aus denen sie abgeleitet wurde.

Die DocDir-Dokumentation (Referenz *DD* und Handbuch *DDMan*) ist nicht Teil dieses Dokuments. Sie liegt im Submodule `external/DocDir` unter `doc/DD` und `doc/DDMan`, ist im DocDir-Repository (<https://github.com/HENSOLDT-MDS-Division/DocDir>) lesbar und lässt sich dort mit `nix build .#docdir.doc.DDColl.pdf` als PDF bauen.

[SN]: dd:urn:uuid:4ed3e1d4-16df-442c-b916-3e254f27ef73
