Der Anwender muss eine Tabelle, ein Bild oder ein Diagramm in einem Markdown-Text in ein eigenes Fragment mit UUID, Namen, Metadaten und Beschriftung umwandeln können:

- Eine Markdown-Tabelle wird ein Tabellen-Fragment (`text.csv`).
- Ein Markdown-Bild, das beim Dokument liegt oder eingebettet ist, wird eine Abbildung mit dem Bild als Objekt (z. B. `object.png`). Alle Bildformate von DocDir müssen unterstützt werden.
- Ein Codeblock in einer Diagrammsprache wird eine Abbildung mit dem Quelltext als Objekt (z. B. `object.plantuml`). Alle Diagrammformate von DocDir müssen unterstützt werden, auch künftig hinzukommende ([][NFR-010]).

Der Text vor dem Objekt behält URN und Links. Das Objekt und der Text danach werden seine ersten Subfragmente, so bleibt die Reihenfolge auch auf Ebenen mit fortlaufenden IDs und in Abschnitten erhalten. Besteht das Fragment nur aus dem Objekt, wird es selbst umgewandelt.

Vor der Umwandlung muss ein Dialog Beschriftung und Namen abfragen und zeigen, welche Fragmente entstehen. Formatierung, die das Ziel nicht darstellen kann (in CSV z. B. Spaltenausrichtung und Fußnoten), muss er nennen; geht bei CSV etwas verloren, ist die Ablage als Markdown-Tabelle vorgewählt.

Verweisen andere Fragmente auf den Text, muss der Dialog wie beim Löschen für jeden Link festlegen lassen, ob er bleibt, auf das neue Fragment, den Text danach oder ein anderes Ziel zeigt oder entfernt wird. Vorgabe ist, dass alle Links auf dem Text, dem übergeordneten Fragment, bleiben. Bis zur letzten Bestätigung ändert sich nichts; ein Abbruch in einem der Dialoge bricht die ganze Umwandlung ab. Ausgeführt wird sie als eine Operation, die ein Rückgängig-Schritt zurücknimmt.

Die Funktion gehört zum visuellen Editor. In Vim und Neovim steht sie nicht zur Verfügung, weil sich Bilddateien dort über das Language Server Protocol nicht anlegen lassen.

[NFR-010]: dd:urn:uuid:c01a8a19-c23e-4f34-a1a0-9a7496544c4f
