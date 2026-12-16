Editor-Funktionen müssen unter Windows und Linux zur Verfügung stehen; der DocDir-Build unter Windows über Docker oder WSL.

Die VSIX enthält den Language Server für Windows und für Linux (statisch gelinkt, musl); geprüft wird unter Linux mit `tools/linux-test/run.sh` und in der CI (Tests, Neovim-Test).
