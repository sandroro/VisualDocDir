VisualDocDir muss alle Objektformate (`object.*`) unterstützen, die die verwendete DocDir-Version verarbeitet, und ein neues Format ohne Änderung an den einzelnen Funktionen aufnehmen können:

- Die Formate müssen an genau einer Stelle beschrieben sein: Endung, Anzeigename, Art (Bild oder Diagramm), Dateiendungen, Sprachen der Codeblöcke, Vorlage und nötige Rahmenzeilen. Laden, Anzeige, Einfügen, Dateiauswahl, Umwandeln ([][STR-018]) und Markdown-Export müssen diese Beschreibung verwenden; auch der visuelle Editor erhält sie vom Kern.
- Ein automatisierter Test muss die Beschreibung mit den Build-Regeln von DocDir vergleichen und fehlschlagen, wenn ein Format fehlt, überzählig ist oder in der Rangfolge abweicht. Er muss auch für den Pull-Request eines DocDir-Updates ([][NFR-009]) laufen.
- Ein automatisierter Test muss für jedes beschriebene Format prüfen, dass es sich in ein eigenes Fragment umwandeln lässt.

Neue Elementarten, die nicht als `object.*` abgelegt werden, sind nicht Teil dieser Anforderung; sie brauchen eine eigene.

[STR-018]: dd:urn:uuid:117c68c7-47e2-4cce-9940-0bfcae738f29
[NFR-009]: dd:urn:uuid:620016cf-c942-4d23-8e1c-000f010b8cc7
