Unter Linux trennt sich VisualDocDir zusätzlich selbst vom Netz – ohne Root-Rechte und ohne zusätzliche Software. Die Prozesse laufen in einem eigenen User- und Netzwerk-Namespace, in dem es nur die Loopback-Schnittstelle gibt. Selbst ein Programm, das die Regeln des Offline-Modus umgehen würde, erreicht dort kein Netz.

Isoliert werden nur VisualDocDir und die Programme, die es startet – nie der Editor selbst:

- **Language Server:** `vdd-lsp` isoliert sich immer. VS Code behält sein Netz.
- **VS Code:** Im Offline-Modus startet die Erweiterung Git, Docker und Nix über `vdd-lsp --isolated`. VS Code selbst und andere Erweiterungen bleiben unberührt.

Docker- und Nix-Daemon laufen außerhalb des Namespaces und werden über ihre lokalen Sockets angesprochen. Für sie sorgen die Regeln des Offline-Modus: Container ohne Netz, Nix ohne Substituter.

Einige Distributionen (z. B. Ubuntu ab 24.04) schränken unprivilegierte User-Namespaces mit AppArmor ein. Dann meldet VisualDocDir, dass die Isolation nicht verfügbar ist – der Language Server in seiner Fehlerausgabe, die Erweiterung als Warnung – und es gelten nur die Regeln des Offline-Modus. Freigeben lässt sich die Isolation mit einem AppArmor-Profil für die VisualDocDir-Programme oder systemweit mit `sysctl kernel.apparmor_restrict_unprivileged_userns=0`.
