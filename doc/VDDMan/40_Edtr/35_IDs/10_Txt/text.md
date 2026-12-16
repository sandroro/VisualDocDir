In Listen mit fortlaufenden IDs (z. B. `SN-01!` … `SN-25!`) erhalten neue Elemente die nächste ID.
Bestehende IDs werden nie automatisch umbenannt, denn sie stehen auch in PDFs, Reviews und Tickets.

Reicht die Stellenzahl nicht mehr aus – nach `SN-99` würde `SN-100` zwischen `SN-10` und `SN-11` einsortiert –, lehnt VisualDocDir das Einfügen mit einem Hinweis ab.
**⋯ → IDs erweitern…** benennt dann nach Bestätigung alle IDs der Ebene mit `git mv` um (`SN-01` → `SN-001`); URNs und Links bleiben unverändert, die Umbenennung wird in `.vdd/lineage.jsonl` protokolliert.
IDs unterschiedlicher Stellenzahl auf einer Ebene meldet VisualDocDir als Warnung.

**IDs tauschen.** DocDir sortiert solche Elemente nach ihrem Namen; verschieben heißt hier, die IDs zweier Nachbarn zu tauschen. **⋯ → Anordnen → ID mit vorheriger/nächster tauschen…** (auch Alt+↑/↓) zeigt zuerst eine Vorschau:

- **Links auf beide**, nach Dokument gruppiert. Sie bleiben gültig, denn DocDir löst Links über die URN in `name.txt` auf – auch Links aus anderen Collections und aus Quellcode zeigen danach auf dasselbe Element. Es ändert sich nur die sichtbare ID: Linkbeschriftung, PDF-Rand, Listen.
- **Erwähnungen im Klartext**, z. B. „siehe SN-05“ in einem Text, einem Kurztitel oder einem Quellcode-Kommentar neben einem DocDir-Link, jeweils mit Datei, Zeile und alt → neu. Jede Erwähnung lässt sich abwählen. Referenzlabels wie `[][SN-05]` bleiben, sie benennen den Link nur im Text.
- Der Hinweis, dass nicht geladene Dokumente – etwa andere Collections – nicht geprüft werden.

**Tauschen** benennt beide Verzeichnisse über einen temporären Namen mit `git mv` um, ändert die gewählten Erwähnungen und protokolliert den Tausch in `.vdd/lineage.jsonl`; **Rückgängig** stellt alles in einem Schritt wieder her. In Vim und Neovim zeigt `:VddSwapUp`/`:VddSwapDown` die Vorschau, `:VddSwapUp replace` (Erwähnungen mitändern) oder `keep` tauscht.
