Von VisualDocDir erzeugte WorkingDirs müssen sich mit DocDir ohne Fehler bauen lassen; dies muss automatisiert gegen die Beispiele und Fixtures aus DocDir getestet werden.

Umgesetzt durch `crates/vdd-core/tests/docdir_build.rs` (`VDD_DOCDIR_BUILD=1`): alle Vorlagen und DocDir-Beispiele werden mit allen Strukturoperationen bearbeitet, geprüft und mit DocDir (Docker, `nixos/nix`) als HTML gebaut; die CI führt den Test bei jedem Push aus.
