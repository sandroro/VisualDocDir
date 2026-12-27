VisualDocDir muss nach festen, lokal ausgewerteten Regeln vorschlagen, was gültig ist, aber besser ginge:

- Abbildung, Bild, Diagramm oder Tabelle als eigenes Element ohne Beschriftung.
- ID eines nummerierten Elements (z. B. einer Anforderung), die nur als Text dasteht, obwohl der Text nirgends dorthin verlinkt. Der Vorschlag muss den Link per Klick einfügen können, ohne den sichtbaren Text zu ändern. Ist das Ziel nicht eindeutig, darf nichts vorgeschlagen werden.
- Anforderung ohne Kurztext oder Überschrift, oder ohne Status, wenn andere Anforderungen des Dokuments einen haben.

Vorschläge müssen als Hinweise von Fehlern und Warnungen unterscheidbar sein und dürfen die Prüfung auf der Kommandozeile nicht fehlschlagen lassen. Sie müssen am Element, in der Übersicht der Probleme und als Diagnose erscheinen.

Jede Regel, die nur Hinweise gibt, muss sich für das Projekt und für ein einzelnes Element abschalten lassen, auch per Klick. Die Einstellung muss in `.vdd/config.json` des Repositorys liegen, damit sie für alle Bearbeiter gilt und die Dokumente unverändert bleiben. Fehler und Warnungen dürfen sich so nicht abschalten lassen.
