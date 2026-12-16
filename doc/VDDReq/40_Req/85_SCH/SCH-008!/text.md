VisualDocDir muss Dokumentvorlagen (`templates/`) und Fragmenttypen (`types/`) aus Konfigurationsordnern lesen, in dieser Reihenfolge: `.vdd/` im Repository-Root, die in `.vdd/config.json` unter `include` genannten Ordner (relativ zum Repository-Root oder absolut, z. B. ein Netzlaufwerk), persönliche Ordner aus den Einstellungen (VS Code `visualdocdir.configDirs`, Standalone-Anwendung `configDirs`, Vim/Neovim `initializationOptions.configDirs`) und zuletzt die mitgelieferten Ordner.
Bei gleichem Namen gilt der erste Ordner; die Herkunft wird angezeigt.
Es sind nur lokale Pfade erlaubt, keine URLs; ein fehlender Ordner wird gemeldet, ohne die übrigen zu beeinträchtigen.
Damit liegt die Konfiguration im Normalfall beim Code im Repository, kann aber bei Bedarf außerhalb liegen.
