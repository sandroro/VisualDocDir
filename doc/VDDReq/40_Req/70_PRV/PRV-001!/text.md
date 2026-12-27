VisualDocDir muss ohne Nix eine HTML-Vorschau eines Dokuments erzeugen, die Aufbau, Nummerierung, automatische Link-Labels, Abbildungs- und Tabellenverzeichnis sowie die generierten Platzhalter annähernd wie der DocDir-HTML-Export darstellt.
Markdown muss sie so gliedern, wie DocDir es liest, auch dort, wo der Editor nur den Quelltext bearbeiten lässt (z. B. verschachtelte Listen, Listen direkt nach einer Überschrift, Definitionslisten); ein automatisierter Test vergleicht das mit Pandoc.
Links müssen in der Vorschau hervorgehoben sein und zu ihrem Ziel führen: im Dokument durch Scrollen, in andere Dokumente und ins Web durch Öffnen; im Offline-Modus (ENV-006) zeigt die Anwendung die Webadresse zum Kopieren.

Diagramme muss die Vorschau mit der Grafik aus dem letzten DocDir-HTML-Build zeigen, sobald es eine gibt, nach einem Build ohne erneutes Öffnen aktualisieren und veraltete Grafiken im Bild als „veraltet“ beschriften; ohne Grafik zeigt sie einen Platzhalter mit aufklappbarem Quelltext.

Die Vorschau muss das unveränderte Stylesheet des DocDir-HTML-Exports und dessen Struktur verwenden: Überschriften nach Gliederungstiefe, IDs und Aliase am Rand. Das Stylesheet muss mit jedem DocDir-Update übernommen werden; ein automatisierter Test vergleicht es mit DocDir.
