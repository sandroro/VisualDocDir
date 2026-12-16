Auf Ebenen mit fortlaufenden IDs (DocDir sortiert nach dem Namen) muss „nach oben/unten verschieben“ die IDs der beiden Nachbarn tauschen.
Vor dem Tausch muss VisualDocDir eine Vorschau zeigen: die Links auf beide Fragmente aus allen geladenen Dokumenten (sie bleiben gültig, weil sie über die URN auflösen; es ändert sich die sichtbare ID) und jede Erwähnung der beiden IDs im Klartext – in Texten, Metadaten und Quelldateien mit DocDir-Links – mit Datei, Zeile und alt → neu.
Jede Erwähnung lässt sich abwählen; Referenzlabels (`[][ID]`, `[ID]: dd:…`) bleiben unverändert. Die Vorschau weist darauf hin, dass nicht geladene Dokumente nicht geprüft werden.
Der Tausch ist ein Plan: Umbenennung über einen temporären Namen mit `git mv`, gewählte Erwähnungen, Eintrag in `.vdd/lineage.jsonl`; er lässt sich in einem Schritt rückgängig machen.
In Vim und Neovim zeigt `:VddSwapUp`/`:VddSwapDown` ohne Argument die Vorschau, `replace` oder `keep` führt den Tausch aus.
