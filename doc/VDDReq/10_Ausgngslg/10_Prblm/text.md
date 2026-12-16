DocDir ist funktional sehr ausgereift (Traceability, Referenzen zwischen Dokumenten, Views, Platzhalter-Generatoren, PDF-/HTML-/CSV-Export, DOORS- und Jira-Import).
Die Bedienung erfolgt jedoch ausschließlich über das Dateisystem: Jeder Abschnitt, jedes Bild und jede nachverfolgbare Tabellenzeile ist ein eigenes Verzeichnis mit mehreren Dateien, UUIDs müssen manuell erzeugt und Referenzen als `dd:urn:uuid:…` von Hand eingetragen werden.

Für Autoren, die „einfach nur dokumentieren“ wollen, ist der Aufwand für das Anlegen der Verzeichnisstruktur hoch; Referenzen sind ohne Werkzeugunterstützung nicht lesbar.
