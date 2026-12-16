DocDir identifiziert Records zusätzlich über SHA-256-Revisionen, die als Hash-Baum über Item und Subfragmente gebildet werden; zusammen mit Git ergibt sich eine manipulationssichere, hash-verkettete Historie.
Eine Abstammung von Identitäten (welche URN ist aus welcher hervorgegangen) kennt DocDir dagegen nicht:
Beim Teilen eines Fragments zeigen bestehende Links weiter auf das ursprüngliche Fragment, auch wenn der gemeinte Inhalt nun in einem neuen Fragment liegt; beim Zusammenführen verschwindet eine URN und Links darauf brechen.
DocDir meldet dies erst beim Build (nicht auflösbare Links, unvollständige Dereferenzierung im Deploy).
Besonders betroffen sind Links aus anderen Dokumenten und Repositories, die nicht im selben Commit angepasst werden können.
