**Einfügen → Abschnitt danach / Text danach** (auch Strg+Umschalt+Enter und Strg+Enter) öffnet den Anlege-Dialog. Er fragt ab, was das neue Fragment braucht, bevor es entsteht:

- **Typ**: Standard ist **Wie Nachbarelement**. Dann gelten die Metadatenfelder des vorherigen Elements – in einer Anforderungsliste also `type: requirement`, `req:status: draft`, Kurztitel und Priorität –, wie VisualDocDir es schon immer gemacht hat. Wahlweise ein **Fragmenttyp** aus den Konfigurationsordnern (siehe „Konfigurationsordner und Fragmenttypen“); in Klammern steht, woher er kommt (Projekt, eingebundener Ordner, persönlicher Ordner, mitgeliefert). Mit dem Typ wechseln die Felder.
- **Überschrift**: nur bei Abschnitten und Typen mit Überschrift.
- **Name** oder **ID**: leer bildet VisualDocDir den Verzeichnisnamen aus der Überschrift bzw. dem Kurztitel (im Stil des Dokuments). Auf Ebenen mit fortlaufenden IDs steht die nächste ID schon da (z. B. `REQ-007`); eine andere ID ist möglich, eine vergebene wird abgelehnt.
- **Metadaten**: Auswahlfelder zeigen die Werte des Schemas (Status, Priorität, Teststufe …). Leere Felder werden nicht geschrieben.

**Enter** in einem Eingabefeld oder **Anlegen** legt das Fragment an; wie jede Strukturänderung lässt es sich rückgängig machen. Das Ergebnis ist ein gewöhnliches DocDir-Fragment: `name.txt` mit neuer URN, `meta.yaml` mit `date` und den eingegebenen Feldern, `text.md`.

**⋯ → Anordnen → Als Fragmenttyp speichern…** macht aus einem Fragment samt Unterfragmenten einen Fragmenttyp des Projekts in `.vdd/types/`; die Überschrift wird zu `{{title}}`, URNs werden nicht übernommen, die Metadatenfelder fragt der Dialog künftig ab.

**Vim und Neovim:** `:VddNew Typ [Titel]` legt ein Fragment eines Typs nach dem aktuellen an (z. B. `:VddNew Anforderung Neustart`); Typen ohne Überschrift bietet die Code-Aktion „Neu nach …“ an.
