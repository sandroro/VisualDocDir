Standardmäßig müssen Importergebnisse gemäß DocDir-Workflow (Gather-Dienst, `data/*`-Branch, Einbindung als Flake-Input) behandelt werden.
Optional müssen sie lokal abgelegt werden können: in einer lokalen Datenbank oder in einem Volume des Docker-Backends; die Einbindung in den Build erfolgt dann über eine lokale Überschreibung des Inputs.
