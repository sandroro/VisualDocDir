DocDir kennt die Record-Typen *Fragment*, *Item*, *Subfragments* und *Annotation*.
Jedes Fragment besitzt genau ein Item und null oder mehr Subfragmente; die Hierarchie der Fragmente bildet den Dokumentbaum.
Ein Fragment vom Typ `article` ist ein Dokument.

Jedes Item besitzt einen global eindeutigen Namen (Uniform Resource Name (URN), in der Regel `urn:uuid:…`), einen Alias, Metadaten, Relationen und genau einen Inhalt: Text (XHTML), Objekt (Bild/PDF) oder Referenz (Einbindung eines anderen Fragments).
Records werden zusätzlich über einen SHA-256-Hash ihres Inhalts (Revision) identifiziert.
