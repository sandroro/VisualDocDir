Beim Anlegen eines Abschnitts oder Texts muss VisualDocDir Name (bei fortlaufenden IDs die vorgeschlagene ID) und Metadaten abfragen, bevor das Fragment entsteht.
Standard ist das bisherige Verhalten: Die Felder kommen vom Nachbarelement (dessen Metadatenfelder, `type` übernommen, `req:status` als `draft`, auf ID-Ebenen `shortText`).
Optional wählt man im Dialog einen Fragmenttyp (SCH-009); dann gelten dessen Felder und Vorgaben, und ein Typ mit Überschrift fragt die Überschrift ab.
Auswahlfelder zeigen die Werte der Schemata. Bereits vergebene oder ungültige Namen werden abgelehnt.
In Vim und Neovim legt `:VddNew Typ [Titel]` ein Fragment eines Typs an; Typen ohne Überschrift stehen auch als Code-Aktion bereit.
VisualDocDir führt damit kein eigenes Metadaten-Konzept ein: Ergebnis sind gewöhnliche DocDir-Fragmente.
