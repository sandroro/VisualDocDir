<!-- Generated from the DocDir document doc/VDDMan by `vdd export-md` – edit the document, not this file. -->

# VisualDocDir für VS Code

## Vorwort

VisualDocDir macht [DocDir](https://github.com/HENSOLDT-MDS-Division/DocDir)-Dokumente in VS Code so einfach bearbeitbar wie ein Textdokument.
DocDir speichert jedes Element eines Dokuments – Abschnitt, Absatz, Bild, Tabellenzeile – als eigenes Verzeichnis mit `name.txt`, `meta.yaml` und Inhaltsdatei und verknüpft Elemente über UUIDs.
VisualDocDir zeigt ein Dokument als fortlaufenden Text, legt die Verzeichnisstruktur im Hintergrund an und zeigt statt UUIDs sprechende Namen.

Die Dateien bleiben DocDir-konform und Git-freundlich: Unveränderte Inhalte werden nie umformatiert, Umbenennungen erfolgen mit `git mv`.

> Dieses Handbuch ist selbst ein DocDir-Dokument (`doc/VDDMan`); die `README.md` der Extension wird daraus mit `vdd export-md` erzeugt.

## Funktionen im Überblick

- **Visueller Editor**: ein Dokument als fortlaufender Text mit Nummerierung wie im DocDir-Export; Abschnitte, Texte und Bilder einfügen, verschieben und löschen, ohne Verzeichnisse von Hand anzulegen.
- **Navigation und Werkzeugleiste**: Gliederung mit Sprung zu jedem Abschnitt, Suche über alle Dokumente, alle Befehle mit ihren Tastenkürzeln in einer Werkzeugleiste.
- **Sprechende Namen statt UUIDs**: Links, Relationen und Referenzen werden mit dem Namen ihres Ziels angezeigt – im visuellen Editor und im Texteditor.
- **Rückwärtsreferenzen**: für jedes Element sichtbar, wer darauf verweist.
- **Traceability**: Relationsgraph, Trace-Matrix, Abdeckung und Auswirkungsanalyse über alle Dokumente; geänderte Ziele markiert und bestätigbar.
- **Anlege-Dialog und Fragmenttypen**: Name, ID und Metadaten beim Anlegen eingeben; Standard wie das Nachbarelement, wahlweise ein frei konfigurierbarer Fragmenttyp aus `.vdd/types`, eingebundenen oder persönlichen Konfigurationsordnern.
- **IDs tauschen mit Vorschau**: fortlaufende IDs zweier Nachbarn tauschen; vorher Links und Erwähnungen im Klartext zeigen, Erwähnungen einzeln mitändern.
- **Objekte in eigene Fragmente umwandeln**: aus Tabellen, Bildern und Diagrammen im Text werden Elemente mit Namen und Beschriftung; Links bleiben oder werden vorher umgehängt.
- **Änderungen vergleichen**: was zwischen zwei Commits, Tags, Branches oder Tagen neu, gelöscht, geändert oder verschoben ist – je Element, fortlaufend oder nebeneinander, als Bericht speicherbar; auch auf der Kommandozeile (`vdd diff`).
- **Löschen mit Linkbehandlung**: verweisende Links werden aktualisiert, entfernt oder bewusst gebrochen.
- **DocDir-Prüfungen beim Tippen**: eindeutige Namen und Aliase, Inhalte, Links, Revisionen, Metadaten gegen die Schemata.
- **Dokument prüfen und reparieren**: findet Markdown, das DocDir ablehnt oder anders liest als gedacht, und behebt mit „Reparieren“, was eindeutig ist; alle Probleme eines Dokuments oder aller Dokumente in einer Liste.
- **Vorschläge**: Hinweise auf fehlende Beschriftungen, IDs ohne Link, unvollständige Anforderungen, Tabellen im Fließtext und sehr lange Texte, meist mit passender Aktion; jede Regel lässt sich abschalten.
- **Metadaten-Unterstützung**: Vervollständigung und Prüfung in `meta.yaml`, mitgelieferte Schemata für Anforderungen und Testfälle.
- **Jira- und DOORS-Import**: Vorgänge selbst betriebener Jira-Instanzen und DOORS-Module über DocDir in die Collection holen; Zugangsdaten im Secret-Store, Ablage im Daten-Branch oder lokal, schreibgeschützte Anzeige mit Link zur Quelle.
- **Offline-fähig**: keine Netzwerkzugriffe, Installation als VSIX-Datei.

## Rundgang in Bildern

Die folgenden Animationen zeigen die wichtigsten Funktionen an einem kleinen Beispiel: Anforderungen und Tests eines Bremsassistenten in einem Git-Repository. In der README und im Marketplace laufen sie als GIF; im DocDir-Export (HTML, PDF) erscheint jeweils das letzte Bild.

![Der visuelle Editor: ein Dokument als fortlaufender Text, gespeichert in den Fragmenten](images/features/editor.gif)

*Abbildung 1: Der visuelle Editor: ein Dokument als fortlaufender Text, gespeichert in den Fragmenten*

![Struktur bearbeiten: Fragment einfügen (Strg+Eingabe) und verschieben (Alt+↑)](images/features/structure.gif)

*Abbildung 2: Struktur bearbeiten: Fragment einfügen (Strg+Eingabe) und verschieben (Alt+↑)*

![Eine Tabelle aus dem Text in ein eigenes Element umwandeln](images/features/promote.gif)

*Abbildung 3: Eine Tabelle aus dem Text in ein eigenes Element umwandeln*

![Link auf ein Element einfügen (Strg+K) – angezeigt mit sprechendem Namen](images/features/link.gif)

*Abbildung 4: Link auf ein Element einfügen (Strg+K) – angezeigt mit sprechendem Namen*

![Dokument prüfen, reparieren und Vorschläge übernehmen](images/features/check.gif)

*Abbildung 5: Dokument prüfen, reparieren und Vorschläge übernehmen*

![Änderungen zwischen zwei Git-Ständen vergleichen (Alt+G)](images/features/compare.gif)

*Abbildung 6: Änderungen zwischen zwei Git-Ständen vergleichen (Alt+G)*

![Relationsgraph: eine Relation durch Ziehen anlegen](images/features/graph.gif)

*Abbildung 7: Relationsgraph: eine Relation durch Ziehen anlegen*

![Trace-Matrix: Anforderungen gegen Testfälle, Lücken rot markiert](images/features/matrix.gif)

*Abbildung 8: Trace-Matrix: Anforderungen gegen Testfälle, Lücken rot markiert*

![Traceability-Diff gegenüber Version 1.0](images/features/diff.gif)

*Abbildung 9: Traceability-Diff gegenüber Version 1.0*

## Installation

Die Extension wird als VSIX-Datei ausgeliefert und enthält den Language Server `vdd-lsp` für Windows und Linux; weitere Software ist für das Bearbeiten nicht nötig.

```
code --install-extension visualdocdir-<version>.vsix
```

Mit Internetzugang lässt sich die Extension auch direkt im VS Code Marketplace (in VS Code: Erweiterungen, Suche nach „VisualDocDir“) bzw. bei Open VSX (VSCodium u. a.) installieren; Beta-Versionen erscheinen dort als Vorabversion („Switch to Pre-Release Version“). Die Store-Pakete enthalten nur den Language Server der eigenen Plattform.

Zum Bauen der DocDir-Ausgaben (PDF, HTML) wird wie bisher Nix benötigt, unter Windows über Docker oder WSL.

Jede Version steht unter **GitHub Releases** des Projekts zum Download bereit:

| Datei | Inhalt |
| --- | --- |
| `visualdocdir-<Version>.vsix` | VS-Code-Extension (Windows und Linux) |
| `THIRD_PARTY_LICENSES.txt` | Lizenzen der mitgelieferten Fremdkomponenten |
| `SHA256SUMS.txt` | SHA-256-Prüfsummen aller Dateien |

Ohne VS Code gibt es denselben visuellen Editor als Standalone-Anwendung, und der Language Server lässt sich in Vim und Neovim nutzen. Beide haben ein eigenes Handbuch: `VDDManApp` (`crates/vdd-app/README.md`) und `VDDManVim` (`editors/vim/README.md`).

Vor der Weitergabe ins abgeschottete Netz lassen sich die Dateien mit `sha256sum -c SHA256SUMS.txt` (unter Windows `Get-FileHash`) prüfen. Der Language Server für Windows ist mit Authenticode signiert, sofern für das Release ein Code-Signing-Zertifikat hinterlegt war; die Signatur zeigt Windows in den Dateieigenschaften. Versionen mit ungerader zweiter Zahl (z. B. `26.1.0`) sind Vorabversionen (Beta), solche mit gerader (z. B. `26.2.0`) stabile Versionen – dasselbe Schema wie im VS Code Marketplace.

## Erste Schritte

1. Den Ordner öffnen, der die DocDir-Dokumente enthält (z. B. das Repository). Die Extension wird aktiv, sobald eine `name.txt` gefunden wird.
2. **VisualDocDir: Open Visual Editor** aus der Befehlspalette ausführen und das Dokument wählen – oder im Explorer per Rechtsklick auf ein Dokumentverzeichnis bzw. über das Buch-Symbol in der Titelleiste einer Fragment-Datei.
3. Im visuellen Editor schreiben; Änderungen werden nach einer halben Sekunde gespeichert.

## Visueller Editor

Der Editor zeigt ein Dokument (DocDir-Artikel) als fortlaufenden Text.
Überschriften sind wie in Vorschau und HTML-Export nach der Gliederungstiefe abgestuft, und der Text hat dieselbe Breite, Schrift und denselben Zeilenabstand.
Links neben jedem Element stehen seine Nummer (z. B. `3.2`), sein Alias und – falls vorhanden – die Zahl der eingehenden Links (`⇠ 3`).
Ein Klick auf den Rand öffnet die Datei des Elements im Texteditor.

Inhalte, die der Editor nicht als formatierten Text darstellen kann – Tabellen, Definitionslisten, HTML, DocDir-Platzhalter, Dateieinbindungen –, erscheinen als beschriftete Quelltextblöcke und können dort direkt bearbeitet werden.
Bilder, Diagramm-Quelltexte, CSV-Tabellen und Referenzen werden angezeigt.

### Navigation und Suche

Links neben dem Text steht die Navigationsleiste mit der Gliederung des Dokuments: alle Abschnitte mit Nummer und Name.
Ein Klick auf einen Abschnitt springt dorthin und setzt den Cursor an seinen Anfang; der Abschnitt an der aktuellen Position ist hervorgehoben.
Unterabschnitte lassen sich mit ▸/▾ auf- und zuklappen.
**Alt+N** oder die Schaltfläche ☰ blendet die Leiste ein und aus; ihr Platz und ihre Breite lassen sich im Layout-Modus ändern (siehe „Info-Panel und Layout“).

Das Suchfeld oben in der Leiste (**Strg+F**) durchsucht alle Dokumente – dieselbe Suche wie beim Einfügen von Links.
Gesucht wird nach Name, Alias, URN und mit Filtern wie `kind:abbildung` oder `doc:VDDMan`.
Treffer im geöffneten Dokument stehen oben; Pfeiltasten wählen, **Enter** springt.
Treffer in anderen Dokumenten (↗) öffnen deren visuellen Editor an der Fundstelle.

### Info-Panel und Layout

Rechts neben dem Text stehen **Meta**, **Relationen** und **Kommentare** des Elements, in dem der Cursor steht. Beim Scrollen bleiben sie stehen; der Inhalt wechselt erst, wenn der Cursor in ein anderes Element kommt – per Klick, Tastatur, Gliederung oder Suche. Auch eine angeklickte Tabelle, ein Bild oder ein Diagramm zählt als Element am Cursor. Ein Klick auf Kürzel und Name oben im Panel scrollt zum Element zurück. **Alt+R** oder „Dokument ▾ → Info-Panel“ blendet alle drei Bereiche ein und aus.

- **Meta:** Auswahlfelder gelten sofort, Textfelder beim Verlassen oder mit Enter; **Esc** verwirft die Eingabe. Passt ein Wert nicht zum Schema, wird das Feld rot und nichts geschrieben. „Alle Metadaten…“ öffnet den vollständigen Dialog, etwa für Elementart und Klassen.
- **Relationen:** Eigene Relationen lassen sich hinzufügen und mit ✕ entfernen, eingehende werden angezeigt. Ein Klick auf das Ziel springt dorthin.
- **Kommentare:** mit Autor und Zeitpunkt; schreiben, bearbeiten und löschen; **Strg+Enter** speichert. Ein angefangener Kommentar bleibt beim Element, solange der Editor offen ist.

Jede Änderung ist ein eigener Schritt für **Strg+Z**. Text-, Struktur- und Panel-Änderungen werden in der umgekehrten Reihenfolge der Eingabe zurückgenommen. Importierte Elemente sind nur lesbar.

**Layout anpassen:** **Alt+L** oder „Dokument ▾ → Layout anpassen…“ schaltet den Layout-Modus ein. Solange er an ist, ist der Text gesperrt. Navigation, Meta, Relationen und Kommentare lassen sich dann an der Titelzeile nach links, rechts oder unten ziehen, mit ✕ ausblenden und an den blauen Balken in der Größe ändern. Mit der Tastatur verschieben die Pfeiltasten den Bereich, dessen Titel den Fokus hat. **Fertig** oder **Esc** behält die Änderungen, **Verwerfen** nimmt sie zurück, **Standardlayout** stellt die Vorgabe wieder her. Außerhalb des Layout-Modus klappt ein Klick auf die Titelzeile den Bereich ein und aus. Hat das Element am Cursor Relationen oder Kommentare, zeigt der zugeklappte Bereich ein farbiges Symbol mit der Anzahl – bei Kommentaren rot für Fehler, gelb für Warnungen, sonst blau.

Das Layout gilt für alle Dokumente und bleibt nach einem Neustart erhalten. Wird das Fenster zu schmal, klappen die seitlichen Bereiche zu Streifen am Rand ein; ein Klick auf den Streifen öffnet den Bereich über dem Text.

### Werkzeugleiste

Über dem Text zeigt die Werkzeugleiste die häufigsten Befehle; alles Weitere liegt in vier Menüs.
Der Tooltip jeder Schaltfläche nennt das gültige Tastenkürzel; aktive Formatierungen sind hervorgehoben, nicht anwendbare Befehle ausgegraut.
Fragment-Befehle wirken auf das Fragment, in dem der Cursor steht.
Beim Scrollen bleibt die Werkzeugleiste sichtbar; lange Zeilen in Code und Tabellen scrollen in ihrem Block.

| Schaltfläche | Befehl | Tastenkürzel |
| --- | --- | --- |
| ☰ | Navigationsleiste ein/aus | Alt+N |
| ⌕ | In allen Dokumenten suchen | Strg+F |
| ↶ / ↷ | Letzte Änderung rückgängig (Text, Struktur oder Info-Panel) / Text wiederholen | Strg+Z / Strg+Y |
| B, I, ‹›, S | Fett, kursiv, Code, durchgestrichen | Strg+B, Strg+I, Strg+\`, Strg+Umschalt+X |
| 🔗 | Link einfügen | Strg+K |
| •≡ / 1.≡ | Aufzählung / Nummerierung: gewählte Absätze werden zur Liste, ein zweiter Klick macht sie wieder zu Absätzen; „- “ bzw. „1. “ am Absatzanfang tippen wirkt genauso | Strg+Umschalt+8 / Strg+Umschalt+7 |
| + ▾ | Menü *Einfügen*: Abschnitt/Text danach oder darin, Bild, Diagramm, Tabelle, Platzhalter, Annotation | Alt+I |
| 💬 ▾ | Menü *Kommentare*: nächster, vorheriger, Liste in der Navigationsleiste | Alt+C (F8 / Umschalt+F8) |
| ⋯ ▾ | Menü *Fragment* (wie ⋯ am Rand): Einfügen, Anordnen, Umwandeln, Meta und Relationen, Annotationen, Quelltext, Traceability, Git, Löschen | Alt+E |
| Dokument ▾ | Menü *Dokument*: Meta des Dokuments, Listenansicht, View-Filter, Namen vereinheitlichen, Als Vorlage speichern, Vorschau (Alt+P), DocDir-HTML-Ansicht, Änderungen vergleichen (Alt+G), Build, Info-Panel (Alt+R), Layout anpassen (Alt+L), Tastenkürzel | Alt+D |
| ⇄ ▾ | Menü *Traceability*: Relationsgraph, Auswirkungsanalyse, Trace-Matrix, Abdeckung | Alt+T |
| ▶ Build | Mit DocDir bauen (HTML, PDF, Volltext-XML, Listen) | Alt+B |

### Tastenkürzel

Alle Tastenkürzel lassen sich ändern. *Dokument → Tastenkürzel…* (Alt+K) zeigt die gültige Belegung, eigene Belegungen und Überschneidungen; *Anpassen…* öffnet die Einstellung `visualdocdir.editor.keybindings`. Dort wird je Aktion eine Taste eingetragen, z. B. `"insert.textAfter": "Alt+Enter"`; `""` entfernt ein Kürzel. Änderungen wirken sofort.

Tasten werden als `Strg+Umschalt+Enter` oder `Mod-Shift-Enter` angegeben (Strg bzw. Mod steht unter macOS für Cmd).

| Aktion | Standard | Name in der Einstellung |
| --- | --- | --- |
| Letzte Änderung rückgängig | Strg+Z | `undo` |
| Text wiederholen | Strg+Y | `redo` |
| Fett | Strg+B | `mark.bold` |
| Kursiv | Strg+I | `mark.italic` |
| Code | Strg+\` | `mark.code` |
| Durchgestrichen | Strg+Umschalt+X | `mark.strike` |
| Link einfügen… | Strg+K | `link.insert` |
| Text-Fragment danach einfügen | Strg+Enter | `insert.textAfter` |
| Abschnitt danach einfügen | Strg+Umschalt+Enter | `insert.sectionAfter` |
| Menü Einfügen | Alt+I | `insert.menu` |
| Nach oben | Alt+↑ | `move.up` |
| Nach unten | Alt+↓ | `move.down` |
| Einrücken (in das vorige Fragment) | Alt+→ | `move.indent` |
| Ausrücken | Alt+← | `move.outdent` |
| Fragment duplizieren | Strg+D | `fragment.duplicate` |
| Tabelle, Bild oder Diagramm in eigenes Fragment… | Alt+O | `fragment.promote` |
| Fragment-Menü | Alt+E | `fragment.menu` |
| Meta und Relationen des Fragments… | Alt+M | `fragment.meta` |
| Annotation (Kommentar) hinzufügen… | Alt+A | `fragment.annotate` |
| Quelltext / visuell | Alt+U | `fragment.source` |
| Nächster Kommentar | F8 | `comment.next` |
| Vorheriger Kommentar | Umschalt+F8 | `comment.prev` |
| Menü Kommentare | Alt+C | `comments.menu` |
| Fragment löschen… (Navigationsleiste) | Entf | `fragment.delete` |
| Navigationsleiste | Alt+N | `nav.toggle` |
| Info-Panel (Meta, Relationen, Kommentare) | Alt+R | `info.toggle` |
| Layout anpassen | Alt+L | `layout.mode` |
| In allen Dokumenten suchen | Strg+F | `search` |
| Dokument-Menü | Alt+D | `document.menu` |
| Menü Traceability | Alt+T | `trace.menu` |
| Vorschau | Alt+P | `preview` |
| Änderungen vergleichen | Alt+G | `compare` |
| Vergleich: nächste / vorherige Änderung | F7 / Umschalt+F7 | `compare.next`, `compare.prev` |
| DocDir-Build | Alt+B | `build.menu` |
| DocDir-HTML-Ansicht an dieser Stelle | Alt+H | `docdir.view` |
| Tastenkürzel | Alt+K | `keys.help` |

### Text bearbeiten

| Aktion | Tastenkürzel |
| --- | --- |
| Fett | Strg+B |
| Kursiv | Strg+I |
| Code | Strg+` |
| Zeilenumbruch im Absatz | Umschalt+Enter |
| Link einfügen | Strg+K |
| Rückgängig / Wiederholen | Strg+Z / Strg+Y |
| Sofort speichern | Strg+S |

Geschrieben wird im Markdown-Dialekt von DocDir.
Nur tatsächlich geänderte Elemente werden gespeichert; unveränderte Inhalte bleiben Byte für Byte erhalten, sodass Git-Diffs klein bleiben.

Mit **⋯ → Quelltext bearbeiten** wird ein Element als Markdown-Quelltext angezeigt und bearbeitet; **Visuell bearbeiten** schaltet zurück.
Bei Elementen, die keine Markdown-Texte sind (HTML, CSV, Diagramme), öffnet derselbe Menüpunkt die Quelldatei.

**Strg+K** fügt einen Link ein: Ziel über alle Dokumente suchen (auch mit Filtern wie `kind:abbildung`), optional einen Relationstyp angeben.
Ohne Markierung entsteht ein Link, den DocDir automatisch beschriftet (`[][Label]`); mit Markierung wird der markierte Text zum Link.
Die Referenzdefinition am Ende des Elements wird automatisch ergänzt; angezeigt wird sofort der Name des Ziels.

**Kopieren und Einfügen** (Strg+C, Strg+X, Strg+V) behält Listen, Code, Hervorhebungen und Links, auch in anderen Elementen und Dokumenten.
Die Referenzdefinitionen eingefügter Links ergänzt der Editor im Zielelement; ist ein Label dort schon anders vergeben, bekommt der Link ein neues (`Ref2`).
Text aus anderen Programmen, etwa aus dem Browser oder aus Word, wird auf Markdown reduziert; Strg+Umschalt+V fügt ihn ohne Formatierung ein.

### Struktur bearbeiten

Beim Überfahren eines Elements erscheint am Rand das Menü **⋯**:

| Menü des Fragments (⋯, Alt+E) | Inhalt |
| --- | --- |
| Einfügen ▸ | Abschnitt danach (Strg+Umschalt+Enter), Text danach (Strg+Enter), Unterabschnitt darin, Text darin – jeweils mit Anlege-Dialog –, Bild (`object.*`), Diagramm ▸, Tabelle (`text.csv`), Platzhalter ▸, Annotation |
| Anordnen ▸ | Nach oben/unten (Alt+↑/↓; bei fortlaufenden IDs: ID tauschen mit Vorschau), Ein-/Ausrücken (Alt+→/←), Verschieben nach…, Kopieren nach…, Duplizieren (Strg+D), IDs der Ebene erweitern…, Als Fragmenttyp speichern… |
| Umwandeln ▸ | Teilen, Zusammenführen, Tabelle, Bild oder Diagramm in eigenes Fragment (Alt+O), Tabellen und Listen in Fragmente teilen und zurück |
| Meta und Relationen… | `meta.yaml`/`meta.json`, Typ, Klassen, Relationen (Alt+M) |
| Annotation hinzufügen… / Annotationen | Kommentare als `@…`-Annotation (Alt+A) |
| Quelltext bearbeiten | Markdown-Quelltext ↔ visuell (Alt+U) |
| Traceability ▸ | Relationsgraph, Auswirkungsanalyse |
| Git ▸ | Verlauf, Änderungen seit dem letzten Commit |
| Löschen… | mit Behandlung verweisender Links |

#### Der Anlege-Dialog

**Einfügen → Abschnitt danach / Text danach** (auch Strg+Umschalt+Enter und Strg+Enter) öffnet den Anlege-Dialog. Er fragt ab, was das neue Fragment braucht, bevor es entsteht:

- **Typ**: Standard ist **Wie Nachbarelement**. Dann gelten die Metadatenfelder des vorherigen Elements – in einer Anforderungsliste also `type: requirement`, `req:status: draft`, Kurztitel und Priorität –, wie VisualDocDir es schon immer gemacht hat. Wahlweise ein **Fragmenttyp** aus den Konfigurationsordnern (siehe „Konfigurationsordner und Fragmenttypen“); in Klammern steht, woher er kommt (Projekt, eingebundener Ordner, persönlicher Ordner, mitgeliefert). Mit dem Typ wechseln die Felder.
- **Überschrift**: nur bei Abschnitten und Typen mit Überschrift.
- **Name** oder **ID**: leer bildet VisualDocDir den Verzeichnisnamen aus der Überschrift bzw. dem Kurztitel (im Stil des Dokuments). Auf Ebenen mit fortlaufenden IDs steht die nächste ID schon da (z. B. `REQ-007`); eine andere ID ist möglich, eine vergebene wird abgelehnt.
- **Metadaten**: Auswahlfelder zeigen die Werte des Schemas (Status, Priorität, Teststufe …). Leere Felder werden nicht geschrieben.

**Enter** in einem Eingabefeld oder **Anlegen** legt das Fragment an; wie jede Strukturänderung lässt es sich rückgängig machen. Das Ergebnis ist ein gewöhnliches DocDir-Fragment: `name.txt` mit neuer URN, `meta.yaml` mit `date` und den eingegebenen Feldern, `text.md`.

**⋯ → Anordnen → Als Fragmenttyp speichern…** macht aus einem Fragment samt Unterfragmenten einen Fragmenttyp des Projekts in `.vdd/types/`; die Überschrift wird zu `{{title}}`, URNs werden nicht übernommen, die Metadatenfelder fragt der Dialog künftig ab.

Neue Elemente erhalten automatisch eine neue URN (`name.txt`), eine `meta.yaml` mit Datum und einen Verzeichnisnamen nach dem Schema der Ebene: mit Sortierpräfix (`25_BgrffUndGrssn`) oder – in Listen mit fortlaufenden IDs – die nächste ID (`STR-011!`) samt Typ und Status `draft` des Vorgängers.
Der Name folgt dem Namensstil des Dokuments – DocDir-Kurzformen (`Ppln`, `AbbrvtnTbl`: erster Buchstabe, dann die Konsonanten; kurze Wörter und Abkürzungen wie `HTML` bleiben) oder ganze Wörter. Ohne erkennbaren Stil gelten die Kurzformen. Weicht ein Name vom Stil ab, meldet die Prüfung ihn mit Vorschlag; die Schnellkorrektur benennt ihn mit `git mv` um. Für ein ganzes Dokument: Menü **⋯** am Dokumentanfang → *Namen vereinheitlichen…* (auf der Kommandozeile: `vdd restyle <Dokument> --style short --apply`).
Das `!` am Ende eines Verzeichnisnamens (`STR-011!`) ist DocDir-Syntax: Der Alias gilt dann im ganzen Dokument (nicht über Collections hinweg) und muss dort eindeutig sein; Links auf das Element heißen wie der Alias („STR-011“ statt „§ 4.1.11“), und das PDF druckt ihn als Kennung am Rand und im Kennungsregister. Das ist für IDs gedacht. An einem Abschnitt ohne ID (`40_Req!`) würde ein Link „Req“ statt „§ 4“ zeigen – die Prüfung meldet das als Hinweis, die Schnellkorrektur entfernt das `!`.

Kommt ein neues Element hinter den größten zweistelligen Präfix (`90_…`) – beim Einfügen, Teilen, Duplizieren oder Verschieben –, fragt der Editor einmal: **Alle umbenennen** gibt allen Elementen der Ebene eine Stelle mehr (`010_` … `090_` per `git mv`, das neue wird `100_…`), **95_… verwenden** nutzt den freien Platz ohne Umbenennung. Mit *Merken, solange der Editor offen ist* gilt die Antwort bis zum Schließen des Editors. Ist auf einer Ebene gar kein Präfix mehr frei, bestätigt man die nötigen Umbenennungen jedes Mal. (DocDir sortiert nach dem Verzeichnisnamen Zeichen für Zeichen: `100_` stünde sonst vor `10_`.)

Beim Verschieben bleibt die URN erhalten; nur das Verzeichnis wird umbenannt, mit `git mv`, damit Git die Verschiebung als Umbenennung erkennt.
Jede Strukturänderung lässt sich mit Strg+Z (Text- und Strukturänderungen in der umgekehrten Reihenfolge der Eingabe) oder über **Rückgängig** im eingeblendeten Hinweis zurücknehmen – auch Löschen und Umbenennen.
Strukturänderungen sind atomar: Vor dem ersten Schreiben wird geprüft, ob die Dateien noch zum geplanten Stand passen (sonst erscheint ein Hinweis, die Aktion erneut auszuführen). Scheitert ein Schritt unterwegs – etwa weil eine Datei gesperrt ist –, wird alles bereits Geänderte zurückgesetzt; ein halb umgebautes Dokument bleibt nicht zurück.

### Fortlaufende IDs

In Listen mit fortlaufenden IDs (z. B. `SN-01!` … `SN-25!`) erhalten neue Elemente die nächste ID.
Bestehende IDs werden nie automatisch umbenannt, denn sie stehen auch in PDFs, Reviews und Tickets.

Reicht die Stellenzahl nicht mehr aus – nach `SN-99` würde `SN-100` zwischen `SN-10` und `SN-11` einsortiert –, lehnt VisualDocDir das Einfügen mit einem Hinweis ab.
**⋯ → IDs erweitern…** benennt dann nach Bestätigung alle IDs der Ebene mit `git mv` um (`SN-01` → `SN-001`); URNs und Links bleiben unverändert, die Umbenennung wird in `.vdd/lineage.jsonl` protokolliert.
IDs unterschiedlicher Stellenzahl auf einer Ebene meldet VisualDocDir als Warnung.

**IDs tauschen.** DocDir sortiert solche Elemente nach ihrem Namen; verschieben heißt hier, die IDs zweier Nachbarn zu tauschen. **⋯ → Anordnen → ID mit vorheriger/nächster tauschen…** (auch Alt+↑/↓) zeigt zuerst eine Vorschau:

- **Links auf beide**, nach Dokument gruppiert. Sie bleiben gültig, denn DocDir löst Links über die URN in `name.txt` auf – auch Links aus anderen Collections und aus Quellcode zeigen danach auf dasselbe Element. Es ändert sich nur die sichtbare ID: Linkbeschriftung, PDF-Rand, Listen.
- **Erwähnungen im Klartext**, z. B. „siehe SN-05“ in einem Text, einem Kurztitel oder einem Quellcode-Kommentar neben einem DocDir-Link, jeweils mit Datei, Zeile und alt → neu. Jede Erwähnung lässt sich abwählen. Referenzlabels wie `[][SN-05]` bleiben, sie benennen den Link nur im Text.
- Der Hinweis, dass nicht geladene Dokumente – etwa andere Collections – nicht geprüft werden.

**Tauschen** benennt beide Verzeichnisse über einen temporären Namen mit `git mv` um, ändert die gewählten Erwähnungen und protokolliert den Tausch in `.vdd/lineage.jsonl`; **Rückgängig** stellt alles in einem Schritt wieder her.

### Bilder und Abbildungen

Ein Bild wird über **⋯ → Bild einfügen…** aus einer Datei oder mit Strg+V aus der Zwischenablage eingefügt.
Mit Beschriftung entsteht eine Abbildung (Element vom Typ `figure` mit dem Bild als Unterelement), ohne Beschriftung ein einfaches Bild.
Unterstützt werden PNG, JPEG, SVG, PDF sowie PlantUML-, Mermaid-, Graphviz-, ditaa- und Pikchr-Quelltexte.

### Diagramme, Tabellen, Platzhalter, Kommentare

**⋯ → Element einfügen** oder **+▾** in der Werkzeugleiste fügt nach dem aktuellen Element ein:

- **Diagramme** (PlantUML, Mermaid, Graphviz, ditaa, Pikchr) mit lauffähigem Startinhalt, mit Beschriftung als Abbildung. Der Quelltext wird direkt im Editor bearbeitet und beim Tippen gespeichert; die Grafik rendert der DocDir-Build.
- **Tabellen** über einen Tabelleneditor mit Zeilen, Spalten und Beschriftung (`text.csv`). CSV-, Markdown- und HTML-Tabellen öffnen sich mit „Tabelle bearbeiten…“ im selben Editor; bei HTML-Tabellen bleiben verbundene Zellen (Zeilen- und Spaltenverbund) erhalten, Zellen werden als HTML bearbeitet. Ein senkrechter Strich `|` lässt sich in jede Zelle normal eintippen; die im Quelltext nötige Schreibweise (`&#124;` außerhalb von Code) setzt der Editor.
- **Platzhalter** für Abkürzungsverzeichnis, Glossar, Definitionen, anzuwendende und referenzierte Dokumente sowie Trace-Tabellen. Der Editor zeigt kursiv, was DocDir voraussichtlich einsetzt.
- **Kommentare** als DocDir-Annotationen (`@Note_…`) mit Zeitpunkt und Autor. Der Autor ist `user.name` aus Git; er steht im Repository und kann im HTML-Export erscheinen, im PDF nicht. Kommentare werden wie das Dokument über Git geteilt; durch Zeitstempel und zufälliges Suffix im Namen entstehen beim Zusammenführen keine Konflikte. Der Rand zeigt 💬 mit der Anzahl; Build-Annotationen mit `err` oder `crit` erscheinen zusätzlich über dem Text. F8 und Umschalt+F8 (oder das Menü 💬 in der Werkzeugleiste) springen zum nächsten bzw. vorherigen Element mit Kommentar; die Navigationsleiste listet unter „Kommentare im Dokument“ alle Kommentare und Build-Annotationen des Dokuments, filterbar nach Schweregrad (`log:severity`: Fehler, Warnungen, Hinweise). Kommentare des Elements am Cursor zeigt und ändert das Info-Panel.

**YAML-Fragmente:** Elemente, die in einer `fragment.yaml` definiert sind (DocDir erzeugt daraus beim Build Verzeichnisse), zeigt der Editor wie normale Elemente – mit Nummer, Namen und Links –, aber schreibgeschützt; „fragment.yaml öffnen“ führt zur Quelle.

### Referenzierte Elemente löschen

Verweisen andere Elemente auf das zu löschende Element oder seine Unterelemente, zeigt ein Dialog alle Links gruppiert nach Quelle.
Für jeden Link oder für alle gemeinsam wird gewählt:

- **Aktualisieren** – der Link zeigt künftig auf ein neues Ziel, das über die Suche gewählt wird;
- **Brechen** – der Link bleibt und wird anschließend als nicht auflösbar gemeldet;
- **Entfernen** – der Link wird entfernt, sein Text bleibt stehen; Relationen werden gelöscht.

Die Vorschau zeigt alle betroffenen Dateien vor dem Ausführen.
Gelöschte Verzeichnisse landen im Papierkorb; der Vorgang wird in `.vdd/lineage.jsonl` protokolliert.

### Teilen, zusammenführen, umwandeln

Unter **⋯ → Umwandeln**:

- **Hier teilen**: Der Text ab dem Absatz mit dem Cursor wird ein neues Element. Der erste Teil behält URN und Links; auf Wunsch erhält der neue Teil die Relation `split-from`.
- **Mit nächstem zusammenführen**: Das folgende Element wird übernommen. Links darauf werden – im Dialog vorbelegt – auf dieses Element umgehängt.
- **Tabelle in Zeilen-Elemente teilen** bzw. **Geteilte Tabelle zusammenführen**, damit einzelne Zeilen referenzierbar werden.
- **Liste in Elemente teilen** bzw. **Geteilte Liste zusammenführen** für nachverfolgbare Listenpunkte.
- **In eigenes Fragment…** (Alt+O, auch als Schaltfläche an Tabellen): macht aus der Tabelle, dem Bild oder dem Diagramm am Cursor ein eigenes Element mit Namen und Beschriftung, das im Tabellen- bzw. Abbildungsverzeichnis erscheint.

Beim Umwandeln in ein eigenes Fragment behält der Text davor URN und Links; das Objekt und der Text danach werden seine ersten Unterelemente. Der Dialog fragt Beschriftung und Namen ab und zeigt, was entsteht. Tabellen werden als CSV abgelegt. Ginge dabei Formatierung verloren, etwa Spaltenausrichtung oder Fußnoten, ist Markdown vorgewählt, und der Dialog nennt die Verluste. Bilder müssen beim Dokument liegen, nicht im Web.

Gibt es Links auf den Text, folgt der Dialog wie beim Löschen: Ohne Änderung bleiben alle Links auf dem Text, dem übergeordneten Element. Einzeln oder für alle lässt sich stattdessen das neue Element, der Text danach oder ein anderes Ziel wählen oder der Link entfernen. Danach zeigt die Vorschau alle Änderungen. **Abbrechen** beendet in jedem Schritt die ganze Umwandlung, ohne etwas zu ändern.

Umwandeln in ein eigenes Fragment, Teilen, Zusammenführen und Löschen werden in `.vdd/lineage.jsonl` protokolliert. Zeigt ein Link auf ein so entfallenes Element, bietet die Schnellkorrektur „Auf Nachfolger umhängen“ das Nachfolgeelement an.

### Kopieren, verschieben, Gliederung

**⋯ → Kopieren / verschieben** dupliziert ein Element oder kopiert bzw. verschiebt es an eine gesuchte Stelle – auch in ein anderes Dokument. Verschieben behält die URN; ein Alias-Konflikt am Ziel wird vorher gemeldet. Kopien erhalten neue URNs, Links innerhalb der Kopie zeigen auf die Kopie.

In der Gliederung der Navigationsleiste lassen sich Einträge ziehen: oberes Viertel davor, unteres Viertel danach, Mitte hinein; mit gedrückter Strg-Taste wird kopiert. Am gewählten Eintrag wirken Alt+Pfeile, Entf und Strg+D. „alle“ zeigt neben den Abschnitten auch Texte, Abbildungen und Tabellen.

### Wer verweist hierauf?

Ein Klick auf `⇠ n` am Rand listet alle Quellen, die auf das Element verweisen, mit Linkart und Relationstyp.
Ein Klick auf eine Quelle springt dorthin – im selben Dokument durch Scrollen, sonst durch Öffnen der Quelldatei an der Stelle des Links.

### Views und Listenansicht

Der Rand zeigt die Views eines Elements. **◐** filtert das Dokument nach einer View: Elemente anderer Views und ihre Unterelemente werden ausgeblendet, Elemente ohne View bleiben sichtbar.

**▤** öffnet die Listenansicht: alle Elemente mit Metadaten eines Schemas (z. B. `req`) als Tabelle mit ID, Name und den Schemafeldern, sortierbar per Klick auf die Spalte und filterbar; ein Klick auf eine Zeile springt zum Element.

### Git-Status, Verlauf und Änderungen

Neue und geänderte Elemente sind am Rand und in der Gliederung farbig markiert (Stand gegenüber dem letzten Commit).

**⋯ → Git → Verlauf…** zeigt die Commits und die Abstammung eines Elements; „vergleichen“ stellt einen Commit dem Arbeitsstand gegenüber. **⋯ → Git → Änderungen seit letztem Commit…** vergleicht das Element mit seinen Unterelementen.

**Änderungen vergleichen (Alt+G):** **Dokument ▾ → Änderungen vergleichen…** zeigt, was sich zwischen zwei Git-Ständen geändert hat.

- **Von** und **Bis** wählen die Stände: Arbeitsstand (auch noch nicht Committetes), letzter Commit, Tag, Branch, Commit oder Datum, auch direkt eingegeben, etwa `v26.1.1`, `a1b2c3d` oder `01.12.2026`. Darunter steht der ermittelte Commit. Daneben lässt sich der Umfang wählen: das Element, das Dokument oder alle Dokumente. Sind zwei Branches auseinandergelaufen, blendet „nur seit der gemeinsamen Basis“ aus, was sich nur im älteren Stand geändert hat.
- Links stehen die geänderten Elemente: neu (`+`), gelöscht (`−`), geändert (`±`) oder nur verschoben oder umbenannt (`↷`). Ein Klick springt zum Element, F7 und Umschalt+F7 zur nächsten und vorherigen Änderung. Die Schaltflächen über der Liste blenden Arten von Änderungen aus, z. B. Kommentare.
- **Fortlaufend** zeigt einen Text mit markierten Einfügungen und Löschungen, **Nebeneinander** den alten Stand links und den neuen rechts. **Formatiert** und **Quelltext** wechseln die Darstellung des Textes. Die Wahl bleibt gespeichert; in schmalen Fenstern gilt immer „Fortlaufend“.
- Ist „Bis“ der Arbeitsstand, lässt er sich hier bearbeiten: mit „Bearbeiten“ oder nebeneinander mit einem Klick in den rechten Text. Strg+Enter speichert, Esc bricht ab. „← Alten Stand übernehmen“ ersetzt den Inhalt eines Elements durch den alten. Strg+Z nimmt beides zurück. Ist „Bis“ ein Commit, ist der Vergleich schreibgeschützt.
- Der Vergleich ist eine Momentaufnahme; über der Liste steht, von wann. Neu verglichen wird nach einer Auswahl anderer Stände, nach einer Änderung im Vergleich und mit „⟳“, nicht von selbst.
- „Im Editor öffnen“ springt zum Element im Dokument. „Bericht speichern…“ schreibt das Angezeigte als eigenständige HTML-Datei.

Importierte und vom Build generierte Inhalte liegen nicht in Git; der Vergleich nennt sie als nicht verglichen.

**Zwei Stände vergleichen (Kommandozeile):** `vdd diff` listet, welche Elemente zwischen zwei Git-Ständen neu (`+`), gelöscht (`−`), geändert (`±`) oder nur verschoben oder umbenannt (`↷`) sind, z. B. für ein Review oder die Änderungsübersicht einer Lieferung:

| Aufruf | verglichen wird |
| --- | --- |
| `vdd diff v26.1.1 doc` | Tag, Branch oder Commit bis Arbeitsstand, auch noch nicht Committetes |
| `vdd diff a1b2c3d..e4f5a6b doc` | Commit bis Commit |
| `vdd diff main...HEAD doc` | nur die Änderungen seit der gemeinsamen Basis |
| `vdd diff --since 01.12.2026 doc` | seit Beginn des Tages bis Arbeitsstand |
| `vdd diff --since 01.12.2026 --until 15.12.2026 doc` | von Beginn des ersten bis Ende des letzten Tages |

Statt `doc` geht auch der Ordner eines Dokuments oder eines Abschnitts. Elemente werden über ihre URN zugeordnet: Umbenannte und verschobene Elemente erscheinen nicht als gelöscht und neu, ein neues Sortierpräfix allein ist keine Änderung. Zwischen Dokumenten verschobene Elemente erkennt der Vergleich, wenn beide Dokumente angegeben sind. Ein Datum bedeutet den letzten Commit des aktuellen Branches vor Beginn bzw. bis Ende des Tages; die erste Zeile der Ausgabe nennt ihn.

- `--summary` zeigt nur die Liste, `--no-comments` lässt Kommentare weg.
- `--format md` schreibt einen Bericht in Markdown, `--format json` Daten für andere Programme, `-o` in eine Datei. `VDD_LANG=de` stellt auf Deutsch um.
- `--merge-base` vergleicht den Arbeitsstand mit der gemeinsamen Basis, etwa `vdd diff --merge-base main doc`.
- `--context doc` löst die Namen von Relationszielen in anderen Dokumenten auf.
- `--exit-code` endet mit 1, wenn es Änderungen gibt, geeignet für die CI; Fehler enden immer mit 2.

### Vorschau

**👁** (Alt+P) zeigt das Dokument ohne DocDir-Build als Leseansicht: Nummerierung, Inhalts-, Abbildungs- und Tabellenverzeichnis, beschriftete Links und der erwartete Inhalt der Platzhalter. Ein View-Filter gilt auch hier. „Als HTML speichern…“ schreibt die Vorschau als eigenständige HTML-Datei. Links sind hervorgehoben: Ziele im Dokument werden angesprungen, Elemente anderer Dokumente und Weblinks geöffnet (Weblinks nicht im Offline-Modus). Verbindlich bleibt der DocDir-Export.

Das Aussehen entspricht dem HTML-Export von DocDir: Die Vorschau verwendet dessen Stylesheet, mit Überschriften nach Gliederungstiefe sowie IDs und Aliasen am Rand. Listen, Tabellen und Absätze gliedert sie so, wie DocDir das Markdown liest: Eine Aufzählung direkt unter einer Textzeile ist auch in DocDir Fließtext und braucht davor eine Leerzeile. Vorlagen der Collection (Farben, Kopf von Anforderungen, Titelseite) wendet nur DocDir selbst an.

**Diagramme** zeigt die Vorschau mit der Grafik aus dem letzten HTML-Build, also so, wie DocDir sie in HTML und PDF verwendet; ein neuer Build aktualisiert die geöffnete Vorschau. Wurde der Quelltext seitdem geändert, trägt die Grafik die Beschriftung „veraltet“. Ohne Build steht dort ein Platzhalter, in dem sich der Quelltext aufklappen lässt. Beim Speichern als HTML werden die Grafiken eingebettet.

## Neue Dokumente und Vorlagen

**VisualDocDir: Neues Dokument aus Vorlage…** (auch im Kontextmenü eines Ordners) legt ein Dokument aus einer Vorlage an: Anforderungsspezifikation, Schnittstellenbeschreibung, Testspezifikation, Technische Notiz oder leeres Dokument. Die Vorlagen enthalten Gliederung, Abkürzungsverzeichnis, anzuwendende Dokumente, Trace-Tabellen und die nötigen Schemata.

**VisualDocDir: Neue Collection…** legt einen Ordner mit `flake.nix` für den DocDir-Build an. Neue Dokumente darin trägt VisualDocDir samt Schemata in die `flake.nix` ein.

Ein Dokument, das von Hand in eine Collection kopiert wurde, fehlt in deren `flake.nix` und kann nicht gebaut werden. Statt mit der Nix-Meldung „does not provide attribute“ zu scheitern, fragt **▶ Build** dann nach, ob VisualDocDir das Dokument samt der verwendeten Meta-Schemata eintragen und danach bauen soll. Die Prüfung meldet ein solches Dokument außerdem als Warnung `document-unregistered`; die Schnellkorrektur trägt es ebenso ein.

**⋯ → Als Vorlage speichern…** speichert ein Dokument oder Teildokument als Projektvorlage in `.vdd/templates`. Vorlagen aus eingebundenen und persönlichen Ordnern erscheinen ebenfalls in der Auswahl (siehe „Konfigurationsordner und Fragmenttypen“).

### Konfigurationsordner und Fragmenttypen

Dokumentvorlagen und Fragmenttypen liegen in **Konfigurationsordnern**. Jeder hat dieselbe Struktur:

```
.vdd/
  config.json        (optional) weitere Ordner einbinden, Vorschläge abschalten
  templates/         Dokumentvorlagen (ganze Dokumente, „Neues Dokument aus Vorlage…“)
  types/             Fragmenttypen (einzelne Fragmente, Anlege-Dialog)
    Anforderung/
      type.json      {"name": "Anforderung", "kind": "text", "ask": ["shortText", "req:priority"]}
      meta.yaml      type: requirement
                     req:status: draft
      text.md        Das System muss …
```

**Wo VisualDocDir sucht**, in dieser Reihenfolge – bei gleichem Namen gewinnt der erste:

1. `.vdd/` im Repository-Root – der Normalfall: Dokumentation und Konfiguration liegen beim Code und werden mit ihm versioniert.
2. Die Ordner aus `.vdd/config.json`, z. B. `{"include": ["../gemeinsame-vorlagen", "Z:/Vorlagen/VDD"]}`. Relative Pfade gelten ab dem Repository-Root, absolute zeigen nach außen (etwa auf ein Netzlaufwerk für mehrere Projekte). Weil der Verweis im Repository steht, sehen alle dieselben Ordner, auch in der Standalone-Anwendung und in Vim.
3. Persönliche Ordner, die nicht ins Repository gehören: Einstellung `visualdocdir.configDirs`.
4. Die mitgelieferten Vorlagen und Typen (Anforderung, Testfall, Kapitel mit Einleitung).

Erlaubt sind nur lokale Ordner und Netzlaufwerke, keine URLs (Air-Gap). Ein fehlender Ordner erscheint als Hinweis im Anlege-Dialog.

**Ein Fragmenttyp** ist ein Ordner mit `type.json`:

| Feld | Bedeutung |
| --- | --- |
| `name` | Anzeigename im Dialog (leer: Ordnername) |
| `description` | Erklärung unter der Auswahl |
| `kind` | `section` (mit Überschrift) oder `text`; leer: wie der Menüeintrag, ein `text.md` mit `# …` macht einen Abschnitt |
| `ask` | Metadatenfelder, die der Dialog abfragt, in dieser Reihenfolge (leer: die Felder aus `meta.yaml`) |

Daneben optional `meta.yaml` mit Vorgaben – gewöhnliche DocDir-Metadaten wie `type`, `req:status` –, Inhaltsdateien (`text.md` …) und Unterordner als Unterfragmente. `{{title}}`, `{{alias}}` und `{{date}}` werden beim Anlegen ersetzt. Ein Typ enthält kein `name.txt`: jedes neue Fragment bekommt eine eigene URN. Ordner mit `type.json` sind keine Dokumente des Arbeitsbereichs.

Ein Typ ist nicht dasselbe wie das DocDir-Feld `type`: „Anforderung“ und „Sicherheitsanforderung“ können beide `type: requirement` setzen und unterschiedliche Felder abfragen. Das Metadaten-Formular schlägt für `type` die Werte der Fragmenttypen und des Arbeitsbereichs vor und zeigt die Gruppe des passenden Schemas zuerst.

## Links und Referenzen im Texteditor

Auch beim Bearbeiten der Dateien selbst (`text.md`, `relations.list`, `reference.txt`, …) hilft VisualDocDir:

- hinter jedem `dd:urn:uuid:…`-Link steht der Name des Ziels (Inlay-Hint);
- beim Überfahren zeigt ein Tooltip Dokument, Alias-Pfad, Art, Relationstyp, Textauszug und Zahl der eingehenden Links;
- nach `dd:` schlägt die Vervollständigung Ziele nach Name, Alias oder URN vor, in `relations.list` mit `?rel=`;
- **Gehe zu Definition** (F12) öffnet das Ziel, **Alle Verweise suchen** (Umschalt+F12) listet die Rückwärtsreferenzen;
- Vorkommen eines `shortName` im Text werden wie bei DocDir als implizite Links erkannt.

Links in Dokumente anderer Repositories werden aufgelöst, wenn diese als Git-Submodule eingebunden oder in der Einstellung `visualdocdir.additionalRoots` eingetragen sind.

## Traceability

Relationen verbinden Elemente über Dokumente hinweg, etwa ein Testfall, der eine Anforderung verifiziert (`relations.list` mit `rel=verify`). Als Relation zählen die Einträge in `relations.list`/`relations.json` und Links im Text mit `rel=`; wahlweise auch einfache Links und Einbindungen.

**Am Element** stehen am Rand die Relationen je Typ, z. B. `verify ←2 →1` (2 eingehend, 1 ausgehend). Ein Klick öffnet den Relationsgraphen, gefiltert auf diesen Typ.

**Werkzeug ⇄ (Alt+T)** und das Elementmenü ⋯ → Traceability bieten:

- *Relationsgraph:* die Relationen des aktuellen Elements im UML-Stil – eingehende links, ausgehende rechts, mit einstellbarer Tiefe (1–6) und Richtung. Ein Klick auf einen Knoten springt zum Element, auch in andere Dokumente; ein Klick auf eine Relation zeigt ihre Aktionen.
- *Auswirkungsanalyse:* welche Elemente transitiv von einer Änderung betroffen sind – Elemente, deren Relationen auf das Element oder einen umgebenden Abschnitt zeigen, und deren Abhängige.
- *Trace-Matrix:* Zeilen (Quellen) und Spalten (Ziele) wählen, jeweils Dokument und Typ; ✓ markiert eine Relation (in beide Richtungen), nicht abgedeckte Zeilen und Spalten sind rot hinterlegt. Ein Klick springt zum Element.
- *Abdeckung:* Elemente eines Typs ohne Relation eines bestimmten Typs, z. B. Anforderungen ohne eingehendes `verify`; ohne Relationstyp die verwaisten Elemente ganz ohne Relation.
- *Traceability-Diff:* die Relationen des Arbeitsstands gegenüber einem Branch, Tag oder Commit (z. B. `main` als Ziel eines Pull-Requests): neue, entfernte und zu prüfende Relationen. Zu prüfen ist eine Relation, deren Ziel sich seit diesem Stand geändert hat – bei einem Abschnitt zählt der ganze Teilbaum – oder deren `rev=` veraltet ist. Ein Klick springt zur Quelle.

**Filter:** Graph, Auswirkungsanalyse, Rückwärtsreferenzen (⇠ → *Filtern…*) und die Zielsuche beim Link einfügen lassen sich nach Relationstyp, Metadaten-Typ, Elementart, Dokument und View filtern.

**Verdächtige Relationen:** Ist eine Relation mit `rev=` auf eine Revision des Ziels festgelegt und hat sich das Ziel seitdem geändert, erscheint sie im Graph gestrichelt mit ⚠, in der Matrix mit ⚠. Im Graphen bestätigt *Bestätigen* im Menü der Relation sie: `rev=` wird auf die aktuelle Revision gesetzt (DocDir-Mechanismus). Die aktuellen Revisionen kommen aus dem letzten DocDir-Build der Stufe *full*.

**Im Quellcode:** Wie in DocDir verweisen Kommentare im Code auf Anforderungen, z. B. `// dd:urn:uuid:…?rel=implement` oder `# dd:urn:uuid:…?rel=verify` in einem Test. VisualDocDir zeigt hinter solchen Links den Namen des Ziels, beim Überfahren dessen Beschreibung, springt mit F12 ins Dokument und warnt vor Links, deren Ziel es nicht gibt. Tippt man in einem Kommentar `dd:`, öffnet VS Code eine Suche über alle Fragmente: Name, Pfad oder ID eintippen, Eintrag wählen – eingefügt wird `dd:urn:uuid:…?rel=implement`, Escape lässt `dd:` stehen. Jeder Eintrag zeigt Elementart und Textanfang; der markierte Eintrag erscheint als Vorschau neben dem Editor, die danach wieder schließt (`visualdocdir.code.linkPreview`). Dasselbe an beliebiger Stelle eines Kommentars mit dem Befehl *VisualDocDir: DocDir-Link einfügen (Suche)*. `visualdocdir.code.linkRelation` setzt eine andere Beziehung (etwa `verify` in Tests), `visualdocdir.code.linkSearch` schaltet die Suche beim Tippen ab; dann schlägt die gewöhnliche Vervollständigung die Ziele vor, sonst bleibt sie im Quellcode außen vor. Am Fragment zählt `</> n` die Code-Stellen; ein Klick öffnet sie, und *Alle Referenzen suchen* (Umschalt+F12) schließt sie ein. Nur Links in Kommentaren zählen, nicht in Zeichenketten. Durchsucht werden gängige Quellcode-Dateien (Einstellungen `visualdocdir.code.links` und `visualdocdir.code.extensions`), ohne Build-Ausgaben und Git-Submodule. Auf der Kommandozeile listet `vdd code-links <Verzeichnis> <Dokumente>` alle Code-Links und endet mit Fehler, wenn einer nicht auflösbar ist – geeignet für die CI.

**Relationen im Graph bearbeiten:** Ein Element auf ein anderes ziehen legt eine Relation an – der Typ wird aus einem kurzen Menü gewählt (DocDir-Typen und die im Projekt verwendeten, *Andere…* zum Eintippen). Einen Pfeil auf ein anderes Element ziehen hängt die Relation dorthin um. Das Menü einer Relation bietet außerdem *Relationstyp ändern…*, *Ziel ändern…* und *Relation entfernen…* (mit Rückfrage); *Relation hinzufügen…* verbindet das Element mit einem beliebigen, noch nicht im Graphen gezeigten Element. Geschrieben wird in `relations.list` (bzw. `relations.json`) der Quelle; ein festgelegtes `rev=` entfällt beim Umhängen. Links im Text behalten ihren Platz, nur Typ und Ziel ändern sich; entfernt werden sie im Text, wo der Linktext stehen bleibt. Jede Änderung lässt sich rückgängig machen.

**Graph ins Dokument übernehmen:** *Ins Dokument übernehmen…* im Graphen fügt den gezeigten Ausschnitt – mit Tiefe, Richtung und Filtern – als PlantUML-Objektdiagramm (`object.plantuml`) nach dem Element ein, mit Bildunterschrift als Abbildung. Das Diagramm ist eine Momentaufnahme und lässt sich wie jedes Diagramm bearbeiten. *PlantUML kopieren* legt den Quelltext in die Zwischenablage.

**Auf der Kommandozeile:** `vdd trace-diff <Git-Stand> <Dokumente>` listet neue (`+`), entfernte (`-`) und zu prüfende (`?`) Relationen gegenüber dem Stand; mit `--fail-on-check` endet es mit Fehler, wenn es zu prüfende gibt – geeignet für die Prüfung eines Pull-Requests in der CI.

## Prüfungen und Schnellkorrekturen

VisualDocDir führt die Prüfungen von DocDir beim Tippen aus und zeigt sie im Fenster **Probleme**: fehlende oder doppelte Namen, Alias-Konflikte (auch `!`-Aliase im Dokument), fehlende Inhalte, nicht auflösbare Links, veraltete Revisionen, ungültige Metadaten sowie Merge-Konfliktmarker und doppelte Sortierpräfixe nach einem Merge. Zusätzlich meldet VisualDocDir Verzeichnisnamen, die vom Namensstil des Dokuments abweichen, und warnt vor Referenzdefinitionen (`[Label]: dd:…`) direkt nach einem Absatz oder Listenpunkt: Markdown liest sie dort als Text, die Links würden in DocDir nicht aufgelöst.

Bei Tabellen weist VisualDocDir auf bekannte Probleme hin: CSV-Zeilen mit falscher Zellenzahl oder offenem Anführungszeichen (der DocDir-Build bricht ab), Semikolon statt Komma, wie es das deutsche Excel schreibt, eine Beschriftung, die DocDir nicht als solche erkennt, sowie in Markdown `\|` außerhalb von Code und überzählige Zellen. Der visuelle Editor zeigt den Hinweis direkt am Element; wo die Lösung eindeutig ist, behebt ihn „Reparieren“ (im Quelltext die Schnellkorrektur „Tabellen in dieser Datei reparieren“). Von selbst wird nichts geändert.

Auch bei Markdown sagt VisualDocDir, was DocDir anders liest als gedacht:

- **Fehler:** `<name>` im Text. DocDir hält es für ein HTML-Element, das es nicht gibt, und der Build bricht ab. Für Text schreibt man `&lt;name>` oder setzt es als Code.
- **Warnung:** eine Aufzählung oder Tabelle direkt unter einer Textzeile; ohne Leerzeile davor wird sie Teil des Absatzes. Ebenso Unterpunkte, die nicht weit genug eingerückt sind: unter `1.` braucht es drei Leerzeichen, unter `-` zwei.
- **Hinweis:** Text direkt unter einer Liste gehört für DocDir zum letzten Punkt, und jede nummerierte Liste beginnt mit 1.

„Reparieren“ im visuellen Editor behebt alles Eindeutige im Element, die Schnellkorrektur im Quelltext eine Stelle oder alle gleichen der Datei.

**Vorschläge** zeigen, was gültig ist, aber besser ginge:

- Abbildung, Bild, Diagramm oder Tabelle (als eigenes Element) ohne Beschriftung
- ID wie `REQ-001`, die nur als Text dasteht; „Verlinken“ macht daraus einen Link, der Text bleibt gleich
- Anforderung ohne Kurztext oder ohne Status
- Tabelle, Bild oder Diagramm im Fließtext; „In eigenes Fragment…“ wandelt das erste um
- Text mit mehr als 600 Wörtern; „Teilen…“ schlägt eine Stelle in der Mitte vor, die sich ändern lässt

Sie sind Hinweise und lassen `vdd check` nicht fehlschlagen. Was nicht passt, schaltet man am Hinweis oder über die Schnellkorrektur ab: „Hier ausblenden“ für dieses Element, „Regel abschalten“ für das Projekt. Das steht unter `checks` in `.vdd/config.json` und gilt für alle, die im Repository arbeiten. Zum Wiedereinschalten den Eintrag dort löschen:

```
{"checks": {"off": ["caption-missing"], "ignore": {"id-unlinked": ["urn:uuid:…"]}, "maxWords": 600}}
```

Die Regeln heißen `caption-missing`, `id-unlinked`, `requirement-incomplete`, `object-inline`, `text-long` (Grenze: `maxWords`), `list-continues` (Text direkt unter einer Liste) und `list-number` (Liste beginnt nicht mit 1). Fehler und Warnungen lassen sich nicht abschalten.

**Dokument prüfen.** *Dokument → Dokument prüfen…* listet alle Probleme des Dokuments oder aller Dokumente auf, nach Schweregrad filterbar; ein Klick springt zum Element. Auf der Kommandozeile macht das `vdd check <Pfad>`.

**DocDir-Version.** Manche Diagrammformate zeichnet erst ein neueres DocDir, Mermaid zum Beispiel ab 1.2.0. VisualDocDir ermittelt, mit welchem DocDir das Dokument gebaut würde, und meldet vor dem Build, was damit nicht geht:

- **Warnung am Diagramm:** Das verwendete DocDir zeichnet das Format nicht. Im Einfügemenü ist es gesperrt, der Tooltip nennt den Grund.
- **Hinweis „bei anderen und in der CI“:** Mit den eigenen Einstellungen funktioniert es, mit dem DocDir der `flake.lock` nicht.
- **Hinweis „nicht bestimmbar“:** etwa bei einem eigenen Fork oder einem Image ohne Versionsnummer. Gesperrt wird dann nichts.

Maßgeblich ist die `flake.lock` der Collection, sofern die Build-Einstellungen kein anderes DocDir wählen: `visualdocdir.build.useDocDirSubmodule`, ein DocDir-Image in `visualdocdir.build.dockerImage` oder `--override-input docdir …` in `visualdocdir.build.extraArgs`. Bei einem DocDir auf dem eigenen Rechner sieht VisualDocDir im Quelltext nach, was es zeichnet. Auf der Kommandozeile gilt die `flake.lock`; ein anderes DocDir nennt `vdd check --docdir <Ordner oder Version>`.

Eine ältere Collection hebt man an, indem man in ihrer `flake.nix` den Commit hinter `github:sandroro/DocDir/` ersetzt und `nix flake lock` ausführt. Danach sollten die Dokumente einmal durchgesehen werden, denn ein neues DocDir kann auch das Aussehen ändern.

Mit Strg+. stehen Schnellkorrekturen bereit, z. B. `name.txt` mit neuer URN anlegen, doppelte URN ersetzen, ungültigen Metadatenwert korrigieren oder einen Namensraum im Dokument deklarieren.

## Metadaten und Schemata

In `meta.yaml` werden Feldnamen und erlaubte Werte vervollständigt und beim Überfahren erklärt.
Grundlage sind die Schemata von DocDir (`kdm`, `glo`, `bib`), die mitgelieferten Schemata `req` (Anforderungen: Status, Priorität, Verifikation, Kategorie) und `tc` (Testfälle) sowie alle `*.meta.item.rnc` im Arbeitsbereich.

Im visuellen Editor öffnet **⋯ → Meta und Relationen…** (Alt+M) ein Formular, das aus den Schemata erzeugt wird. Felder und Werte tragen lesbare Namen („Priorität: Muss“ statt `req:priority: must`); der Schlüssel und die Beschreibung aus dem Schema stehen im Tooltip des Feldnamens.

- **Gruppen:** Zuerst das Schema, das zum Typ des Elements gehört (Anforderung → `req`, Testfall → `tc`), und jedes Schema, in dem schon ein Wert steht; darunter **Allgemein** mit Kurztitel, Typ und Datum. Weitere DocDir-Felder (Autor, Herausgeber, Kurzname, Views, Sprache, Klassifikation) erscheinen, sobald sie einen Wert haben, oder über **+ Feld hinzufügen**.
- **Eingaben:** Wenige kurze Werte sind Umschalter (ein zweiter Klick auf den gewählten Wert leert das Feld), längere Aufzählungen Auswahllisten mit „nicht festgelegt“; Views werden angekreuzt.
- **Relationen:** eigene Relationen mit Typ und Anzeigename des Ziels, zum Hinzufügen und Entfernen; darunter die eingehenden Relationen anderer Elemente (nur Anzeige).
- **Erweitert:** Elementart (`type.txt`) und Klassen (`class.list`), die Felder weiterer Schemata des Dokuments und noch nicht eingebundene Schemata, die sich mit einem Klick einbinden lassen; „Schema anzeigen“ öffnet die Beschreibung des Schemas.

Gespeichert wird mit **Speichern** oder Strg+Enter, und zwar nur, was sich geändert hat. Das Formular bearbeitet auch `meta.json` (die Reihenfolge der Felder bleibt erhalten) und die Relationen des Elements (`relations.list` bzw. `relations.json`).

## Mit DocDir bauen

**▶ Build** in der Werkzeugleiste, **VisualDocDir: Dokument mit DocDir bauen…** oder das Kontextmenü eines Ordners baut das Dokument mit der echten DocDir-Pipeline: HTML, HTML in einer Datei, PDF, das Volltext-XML mit Revisionen, die Elementliste oder die Build-Annotationen (beide als CSV und XLSX).
Gebaut wird der aktuelle Arbeitsstand einschließlich noch nicht committeter Dateien; das Dokument muss in einer Collection mit `flake.nix` liegen.

Der Build läuft über lokales Nix oder – unter Windows üblich – über Nix in einem Docker-Container (Docker Desktop oder Rancher Desktop muss laufen). Ein Docker-Volume hält den Nix-Store, sodass nur der erste Build lange dauert. Während des Builds zeigt die Statusleiste unten links Dokument, Format und Laufzeit, der Knopf im Editor pulsiert. Danach steht dort ✓ (Klick öffnet das Ergebnis) oder ✗ (Klick öffnet das Protokoll), zusätzlich erscheint eine Meldung. Das Protokoll mit Start- und Endzeit steht in der Ausgabe „VisualDocDir Build“; das Ergebnis liegt in `.vdd/build/<Dokument>-<Format>`.
Nach einem Build des Volltext-XML prüft VisualDocDir angegebene Revisionen (`rev=`) gegen diesen Stand.

Einstellungen unter `visualdocdir.build`: Backend (`auto`, `nix`, `docker`), Docker-Image, Store-Volume, Flake-Attribut, DocDir aus dem Submodule statt aus dem in `flake.lock` festgelegten Stand (für Netze ohne GitHub; Submodule mit LF auschecken) sowie weitere `nix build`-Argumente (z. B. `--offline` im abgeschotteten Netz).

**Meldungen am Element:** Fehler aus dem Build-Protokoll und die Build-Annotationen von DocDir (z. B. Abkürzungen ohne Erklärung) erscheinen in der Ansicht „Probleme“ und im visuellen Editor direkt über dem betroffenen Element; fehlerhafte Schemadateien werden mit Zeile gemeldet. Der nächste Build ersetzt die Meldungen.

**DocDir-Ansicht:** **⧉** in der Werkzeugleiste oder ⋯ → „In DocDir-Ansicht zeigen“ öffnet daneben den HTML-Export des letzten Builds an genau diesem Element. Gibt es noch keinen, bietet VisualDocDir an, ihn zu bauen; nach jedem Build wird die Ansicht aktualisiert.

**Diagramme:** Neben dem Quelltext zeigt der Editor die Grafik aus dem letzten HTML-Build. Wurde der Quelltext seitdem geändert, auch in einem anderen Programm, weist er darauf hin; „HTML bauen“ aktualisiert die Grafik.

Damit Elementliste und Build-Annotationen verfügbar sind, schaltet die `flake.nix` die DocDir-Stufen `list` und `log-annotations` zu; neue Collections von VisualDocDir tun das automatisch.

## Offline-Betrieb

VisualDocDir selbst braucht kein Netz: Die VSIX-Datei enthält den Language Server, es gibt keine Telemetrie. Für DocDir-Builds im abgeschotteten Netz werden die Nix-Pakete einmal auf einem Rechner mit Netzzugang vorbereitet:

- **DocDir-Image (empfohlen):** `docker pull ghcr.io/sandroro/docdir:v1.2.0` auf dem Rechner mit Netzzugang, bei Bedarf mit `docker save` und `docker load` übertragen (rund 1 GB komprimiert). Es enthält Nix, DocDir und alle Werkzeuge. Mit der Vorgabe `auto` in `visualdocdir.build.dockerImage` nimmt VisualDocDir es von selbst, wenn die Collection denselben DocDir-Stand und keine weiteren Flake-Eingänge außer Importen verwendet oder das Dokument in einer `docdir.toml` steht; sonst `nixos/nix`. Das Build-Protokoll nennt das Image. Importe brauchen weiterhin `nixos/nix` und Netz.
- **Eigenes Docker-Image:** `tools/offline/make-image.sh` erzeugt das Image `visualdocdir/docdir-nix:<DocDir-Commit>` mit Nix, DocDir und allen Abhängigkeiten (rund 6 GB) und speichert es als Datei. Im abgeschotteten Netz: `docker load -i <Datei>`, dann in den Einstellungen `visualdocdir.build.dockerImage` auf dieses Image, `visualdocdir.build.nixStoreVolume` auf einen neuen Namen (z. B. `vdd-nix-offline`) und `visualdocdir.build.offline` einschalten.
- **Natives Nix:** `tools/offline/export-store.sh` erzeugt einen Binary-Cache (Verzeichnis) samt den Flake-Eingängen als Archive. Auf dem Zielrechner wird er einmal in den Nix-Store importiert (`nix copy --all --from file:///<Pfad> --no-check-sigs`); danach baut VisualDocDir mit `visualdocdir.build.offline` und den in `tools/offline/README.md` genannten `--override-input`-Argumenten in `visualdocdir.build.extraArgs`.

Neue Collections erhalten eine `flake.lock` mit denselben DocDir- und nixpkgs-Ständen, mit denen VisualDocDir seine eigenen Dokumente baut; so passen ihre Builds zum vorbereiteten Image bzw. Cache.

### Offline-Modus

Für vertrauliche Dokumente lässt sich VisualDocDir so einstellen, dass keine Komponente Daten ins Netz senden kann. Alle externen Programme – Git, Docker, Nix, Browser, PowerShell – startet VisualDocDir an einer einzigen Stelle; dort greifen die Regeln des Offline-Modus. Ein Test im Quellbaum stellt sicher, dass es keine weiteren Stellen gibt.

**Einschalten.**

- Einstellung `visualdocdir.offline` in den Benutzereinstellungen. Ein Arbeitsbereich kann sie nicht abschalten.
- Der Language Server `vdd-lsp` und das Kommandozeilenwerkzeug `vdd` arbeiten immer offline.

Der Modus ist zunächst aus, weil der erste DocDir-Build ohne Offline-Image oder Binary-Cache Pakete herunterlädt.

**Was im Offline-Modus gilt.**

- Git-Befehle mit entferntem Repository (`fetch`, `pull`, `push`, `clone`, `ls-remote` …). Lokale Git-Befehle – Umbenennen mit `git mv`, Status, Verlauf, Traceability-Diff – funktionieren; Git darf nur lokale Pfade verwenden.
- DocDir-Builds laufen mit `--offline`: im Docker-Container ohne Netz (`--network none`) und ohne Image-Download (`--pull never`), mit Nix ohne Substituter und ohne entfernte Builder. Dafür braucht es das Offline-Image oder den Binary-Cache (siehe oben).
- `docker pull`, `docker build`, andere Docker-Daemons (`-H`, `--context`, `DOCKER_HOST` auf einem anderen Rechner) und Netzwerkwerkzeuge wie `curl`, `wget` oder `ssh` werden abgelehnt.
- Proxy-Einstellungen aus der Umgebung (`HTTPS_PROXY`, `npm_config_https_proxy` …) werden an keines der gestarteten Programme weitergegeben.
- Links ins Netz werden nicht geöffnet. Gebaute HTML-Seiten öffnen in der DocDir-Ansicht statt im Browser.
- Abgelehnte Befehle erscheinen mit Begründung im Build-Protokoll oder als Meldung.

**Ausnahme: Importe.** Einen Jira- oder DOORS-Import startet man selbst; die Daten holt DocDir, VisualDocDir gibt nur die Parameter vor. Genau dieser DocDir-Lauf darf ins Netz (mit den Proxy-Einstellungen der Umgebung), auch im Offline-Modus; das Import-Protokoll vermerkt es mit „Offline-Modus: nur dieser DocDir-Import läuft mit Netz“. Alles andere bleibt offline.

**Immer, auch ohne Offline-Modus.**

- Keine Telemetrie, keine Downloads zur Laufzeit.
- Die DocDir-Ansicht lädt nur Dateien des gebauten Dokuments: Eine Content Security Policy blockiert Skripte, Bilder, Schriften und Formulare fremder Server sowie jede Verbindung, die eine Seite selbst aufbauen will.

### Netz-Isolation unter Linux

Unter Linux trennt sich VisualDocDir zusätzlich selbst vom Netz – ohne Root-Rechte und ohne zusätzliche Software. Die Prozesse laufen in einem eigenen User- und Netzwerk-Namespace, in dem es nur die Loopback-Schnittstelle gibt. Selbst ein Programm, das die Regeln des Offline-Modus umgehen würde, erreicht dort kein Netz.

Isoliert werden nur VisualDocDir und die Programme, die es startet – nie der Editor selbst:

- **Language Server:** `vdd-lsp` isoliert sich immer. VS Code behält sein Netz.
- **VS Code:** Im Offline-Modus startet die Erweiterung Git, Docker und Nix über `vdd-lsp --isolated`. VS Code selbst und andere Erweiterungen bleiben unberührt.

Docker- und Nix-Daemon laufen außerhalb des Namespaces und werden über ihre lokalen Sockets angesprochen. Für sie sorgen die Regeln des Offline-Modus: Container ohne Netz, Nix ohne Substituter.

Einige Distributionen (z. B. Ubuntu ab 24.04) schränken unprivilegierte User-Namespaces mit AppArmor ein. Dann meldet VisualDocDir, dass die Isolation nicht verfügbar ist – der Language Server in seiner Fehlerausgabe, die Erweiterung als Warnung – und es gelten nur die Regeln des Offline-Modus. Freigeben lässt sich die Isolation mit einem AppArmor-Profil für die VisualDocDir-Programme oder systemweit mit `sysctl kernel.apparmor_restrict_unprivileged_userns=0`.

### Firewall-Regeln unter Windows

Windows kennt keine vergleichbare Isolation ohne Administratorrechte. Stattdessen liegt das Skript `vdd-firewall.ps1` bei, das in der Windows-Firewall ausgehende Verbindungen der VisualDocDir-Programme sperrt – und nur ihre. Die Regeln stehen in der Gruppe „VisualDocDir“ und sind an den Pfad der Programme gebunden; VS Code, Edge, WebView2, Git, Docker und alle anderen Programme behalten ihr Netz. Verbindungen zu `127.0.0.1` filtert die Windows-Firewall nicht.

- **VS Code:** Der Befehl „VisualDocDir: Netz für den Language Server sperren (Windows-Firewall)“ legt die Regel für den mitgelieferten Language Server an.
- Das Skript fragt nach Administratorrechten (Benutzerkontensteuerung). `-List` zeigt die Regeln, `-Remove` entfernt sie, `-Program` nennt andere Programme (mehrere durch `;` getrennt).
- Nach einem Update in einen neuen Ordner das Skript erneut ausführen; Regeln für nicht mehr vorhandene Programme räumt es dabei auf.

Grenzen: Git, Docker und Nix, die VisualDocDir startet, sind eigene Programme und werden nicht gesperrt – für sie gelten die Regeln des Offline-Modus.

## Importe (Jira, DOORS)

VisualDocDir holt Jira-Vorgänge mit DocDirs eigenem Werkzeug `gather-jira` über das Build-Backend (Nix im Docker-Container oder natives Nix) und macht daraus ein DocDir-Dokument der Collection. Unterstützt werden selbst betriebene Jira-Instanzen (Server, Data Center) über die REST-API v2.

**Jira einrichten:** Befehl *VisualDocDir: Import einrichten (Jira, DOORS)…*, Auswahl „Jira“ (auch im Kontextmenü eines Ordners unter „VisualDocDir“). Abgefragt werden Name des Import-Dokuments, Titel, Server-URL, JQL-Abfrage, Anmeldung und Ablageort. VisualDocDir legt dann an:

- den Rahmen des Dokuments unter `imports/<Name>` (Titel, Link zur Abfrage); DocDir füllt ihn beim Bauen mit den Vorgängen,
- den Eintrag in der `flake.nix` der Collection (Daten als Flake-Input `jira-<Name>` und das Dokument `<Name>`) sowie `nix/vdd-import.nix`,
- die Verbindung in der Einstellung `visualdocdir.import.sources`.

**Anmeldung:** Benutzer mit Passwort oder API-Token (HTTP Basic) oder persönliches Zugriffstoken (Bearer). Passwort, Token und die Passphrase eines Client-Schlüssels liegen nur im Secret-Store von VS Code, nie in Einstellungen oder im Repository. Für den Abruf schreibt VisualDocDir sie in eine temporäre `netrc`- bzw. `.curlrc`-Datei in einem privaten Verzeichnis, das danach in jedem Fall gelöscht wird. Ändern: *Zugangsdaten für Import setzen…*, löschen: *Zugangsdaten für Import löschen…*.

**Zertifikate und Proxy** werden in `visualdocdir.import.sources` ergänzt:

| Feld | Bedeutung |
| --- | --- |
| `name`, `kind` | Name des Import-Dokuments, `jira` |
| `url`, `jql` | Server (ohne `/rest/api/2`) und Abfrage |
| `auth`, `user` | `password`, `token` oder `none`; Benutzer für `password` |
| `caFile` | PEM-Datei mit eigenen CA-Zertifikaten |
| `clientCert`, `clientKey` | Client-Zertifikat und Schlüssel (PEM) |
| `proxy`, `noProxy` | Proxy und Ausnahmen |

Dateien sind relativ zur Collection oder absolut angegeben. Die Proxy-Variablen der Umgebung (`HTTPS_PROXY` usw.) werden ebenfalls übergeben.

**Importieren:** *VisualDocDir: Import ausführen*. Der Fortschritt (Vorgänge x–y von n) erscheint als Meldung, das Protokoll in der Ausgabe „VisualDocDir Import“. Typische Fehler (Anmeldung, Zertifikat, Erreichbarkeit, JQL) werden benannt. Schlägt ein Import fehl, bleiben die Daten des letzten Imports erhalten.

**Ablage** (Standard: DocDir-Workflow):

- *Daten-Branch:* Die Daten werden als nächster Commit des Branches `data/jira-<Name>` gespeichert, ohne Arbeitsverzeichnis und Index zu berühren. Damit andere und der CI-Build sie bekommen, den Branch pushen.
- *Lokales Verzeichnis:* `.vdd/import/<Name>/data` in der Collection, nicht versioniert.
- *Docker-Volume:* Volume `vdd-import` des Build-Backends.

Beim Bauen übergibt VisualDocDir die Daten mit `--override-input` an Nix, aus der lokalen Kopie, dem Daten-Branch oder dem Volume. Fehlen sie, bauen die übrigen Dokumente der Collection trotzdem.

**Anzeige:** Die importierten Projekte erscheinen in der Dokumentauswahl als „importiert, schreibgeschützt“. Vorgänge zeigen Schlüssel und Status am Rand und „↗ Jira“ als Link auf den Vorgang; Beschreibungen und Kommentare in Jira-Markup werden formatiert angezeigt. Bearbeiten ist nicht möglich, der nächste Import ersetzt den Inhalt. Eigene Dokumente können auf Vorgänge verlinken (`dd:urn:jira:issue:<id>`); diese Links werden aufgelöst und mit dem Vorgangstitel angezeigt.

**Testen ohne Jira:** `node tools/jira-mock/server.mjs` startet eine kleine Jira-REST-API mit Beispielvorgängen (Anmeldung `tester`/`secret` oder Token `token-123`, optional HTTPS mit Client-Zertifikat); aus dem Docker-Container ist sie als `http://host.docker.internal:8089` erreichbar.

**DOORS:** Die Synchronisation mit DOORS ist Sache von DocDir: Sein Gather-Dienst (`gather-doors`) exportiert die Module regelmäßig und pusht sie in einen Branch `data/doors-<Name>`. VisualDocDir bindet diese Daten an.

- *Einrichten:* *Import einrichten (Jira, DOORS)…*, Auswahl „DOORS“. Abgefragt werden der Name, das Verzeichnis des Moduls in den Daten (in der Regel die Modul-ID) und der Ablageort. In die `flake.nix` kommen der Flake-Input `doors-<Name>` und das Dokument; DocDirs `import-doors` erzeugt daraus beim Bauen das ganze Dokument.
- *Importieren:* *Import ausführen* holt den Branch vom Remote (`git fetch`, Standard `origin`, einstellbar über `remote`) und wandelt das Modul für die Anzeige mit DocDir um. Gibt es kein Remote, wird ein lokaler Branch dieses Namens verwendet.
- *gather-doors hier ausführen:* Mit `dataserver`, `licenseserver`, `user` und `modules` (je `<Modul-ID>,/<Projekt>,<Modulname>`) in `visualdocdir.import.sources` ruft VisualDocDir `gather-doors` selbst im Build-Backend auf; das Passwort liegt im Secret-Store und wird nur als temporäre Datei übergeben. Das setzt DocDirs DOORS-Client (`wine-doors`, aus dem DOORS-Installer) im Nix-Store voraus.
- *Anzeige:* wie bei Jira schreibgeschützt; „↗ DOORS“ öffnet das Objekt über seinen `doors://`-Link im DOORS-Client.

Zum Ausprobieren ohne DOORS erzeugt `node tools/doors-sample/make-sample.mjs <Verzeichnis>` ein kleines Modul im Format von `gather-doors`.

## Elemente suchen

**Gehe zu Symbol im Arbeitsbereich** (Strg+T) durchsucht alle Elemente. Filter lassen sich kombinieren:

| Eingabe | Findet |
| --- | --- |
| `standalone` | Name, Alias-Pfad oder URN enthält den Text |
| `kind:abbildung` | alle Abbildungen (auch `section`, `table`, `image`, …) |
| `doc:VDDReq` | nur Elemente des Dokuments `VDDReq` |
| `type=requirement req:status=draft` | Elemente mit diesen Metadaten |

## Revisionen

Links mit `rev=` werden mit den Revisionen des letzten DocDir-Builds verglichen (Datei `fragment.full.xml` der `full`-Stufe, z. B. `nix build .#VDDReq-full`).
Ist das Ziel seither geändert, erscheint eine Warnung; die Schnellkorrektur setzt die Revision auf den aktuellen Stand.

## Einstellungen

| Einstellung | Bedeutung |
| --- | --- |
| `visualdocdir.server.path` | eigener Pfad zu `vdd-lsp` (leer: mitgelieferter Server) |
| `visualdocdir.externalUrns` | URNs von Dokumenten außerhalb des Arbeitsbereichs, die nicht als defekt gemeldet werden |
| `visualdocdir.additionalRoots` | weitere Ordner mit DocDir-Dokumenten zur Linkauflösung |
| `visualdocdir.offline` | Offline-Modus: keine Weblinks, Builds ohne Netz, Git nur lokal; nur ein selbst gestarteter DocDir-Import läuft mit Netz (nur in den Benutzereinstellungen; siehe „Offline-Betrieb“) |
| `visualdocdir.configDirs` | persönliche Konfigurationsordner mit `templates/` und `types/` (nach `.vdd/` und `.vdd/config.json`; siehe „Konfigurationsordner und Fragmenttypen“) |
| `visualdocdir.code.links`, `visualdocdir.code.extensions` | DocDir-Links in Quellcode-Kommentaren und die durchsuchten Dateiendungen |
| `visualdocdir.code.linkSearch` | Suche über alle Fragmente beim Tippen von `dd:` in einem Kommentar (Standard: an) |
| `visualdocdir.code.linkPreview` | Vorschau des markierten Fragments neben dem Editor während dieser Suche (Standard: an) |
| `visualdocdir.code.linkRelation` | Beziehung der so eingefügten Links (Standard: `implement`; leer: ohne) |
| `visualdocdir.revisionFiles` | `fragment.full.xml`-Dateien für die Revisionsprüfung (leer: automatisch suchen) |

## Bekannte Einschränkungen

- Rückgängig gilt für die letzten 50 Strukturänderungen eines geöffneten Editors; nach dem Schließen liegt Gelöschtes weiterhin im Papierkorb.
- Im Lösch-Dialog gilt „Aktualisieren“ für alle Links mit demselben neuen Ziel.
- Die Grafik eines Diagramms entsteht im DocDir-Build; bis zum nächsten Build zeigt der Editor die letzte gerenderte Fassung.
- In HTML-Tabellen mit Zellverbund lassen sich Zeilen nur am Ende anfügen oder entfernen.
- Elemente aus einer `fragment.yaml` werden in der YAML-Datei bearbeitet.
- Die Vorschau ist eine Annäherung an den DocDir-HTML-Export.
- Die Extension und der Language Server laufen unter Windows und Linux; macOS ist nicht getestet.
- Innerhalb einer nach Namen sortierten Ebene (Anforderungen mit ID wie `REQ-001!`) bestimmt der Name die Reihenfolge; Verschieben ist dort nur in einen anderen Abschnitt möglich.
- Der DocDir-Build braucht beim ersten Lauf Netzzugang für Nix-Pakete, sofern sie nicht im Store-Volume oder einem Offline-Image liegen.
- Der Jira-Import nutzt die REST-API v2 (`/rest/api/2/search`) über DocDirs `gather-jira`; Jira Cloud hat diese Suche abgekündigt, unterstützt sind selbst betriebene Instanzen.
- Der DOORS-Import ist mit Beispieldaten im Format von `gather-doors` getestet, noch nicht mit einer echten Aufzeichnung. `gather-doors` direkt aus VisualDocDir braucht DocDirs DOORS-Client im Nix-Store.

## Anhänge: Metadaten-Schemata

VisualDocDir liefert folgende Schemata mit; jedes ist in einem eigenen Dokument beschrieben, das im PDF des Handbuchs als Anhang folgt:

- *Metadaten-Schema `req`: Anforderungen*
- *Metadaten-Schema `tc`: Testfälle*
- *Metadaten-Schema `glo`: Glossar und Abkürzungen*
- *Metadaten-Schema `bib`: Literaturangaben*
- *Metadaten-Schema `kdm`: Dokumentkopf (KDM)*

Jedes Dokument zeigt Felder, zulässige Werte, den Quelltext und ein Beispiel-Element in drei Darstellungen: Karte, Tabelle und Kompakt. In Dokumenten mit den Vorlagen aus `tools/docdir` wählt die Klasse `vdd-card`, `vdd-table` oder `vdd-compact` in der `class.list` eines Elements die Darstellung seiner Metadaten.

Die Dokumente werden mit `vdd schema-doc doc` aus den Schemadateien erzeugt.

## Lizenz

GPL-3.0-or-later, kompatibel zu DocDir.

Die Lizenzen der mitgelieferten Fremdkomponenten (Rust-Crates und npm-Pakete) stehen in `THIRD_PARTY_LICENSES.txt` in der Extension und unter GitHub Releases.
