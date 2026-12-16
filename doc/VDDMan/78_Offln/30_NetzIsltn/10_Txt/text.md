Unter Linux trennt sich VisualDocDir zusätzlich selbst vom Netz – ohne Root-Rechte und ohne zusätzliche Software. Die Prozesse laufen in einem eigenen User- und Netzwerk-Namespace, in dem es nur die Loopback-Schnittstelle gibt. Selbst ein Programm, das die Regeln des Offline-Modus umgehen würde, erreicht dort kein Netz.

Isoliert werden nur VisualDocDir und die Programme, die es startet – nie der Editor selbst:

- **Language Server:** `vdd-lsp` isoliert sich immer, in VS Code ebenso wie in Neovim und Vim. Neovim, Vim und VS Code behalten ihr Netz.
- **VS Code:** Im Offline-Modus startet die Erweiterung Git, Docker und Nix über `vdd-lsp --isolated`. VS Code selbst und andere Erweiterungen bleiben unberührt.
- **Standalone-Anwendung:** Im Offline-Modus isoliert sie sich samt ihrem Fenster – beim Linux-Paket WebKitGTK mit allen WebKit-Prozessen, in der Browser-Variante Chromium oder Edge; der Editor erreicht den lokalen Server im selben Namespace. Mit `--no-window` (nur Server, für einen fremden Browser) bleibt sie ohne Isolation, weil der fremde Browser sie sonst nicht erreichen würde.

Importe bleiben trotzdem möglich: Vor dem Wechsel in den Namespace startet die Standalone-Anwendung einen kleinen Helfer, der draußen bleibt und nur die Importe ausführt, die man selbst startet. Alles andere – Fenster, Server, Builds, Language Server – bleibt im Namespace. Bricht man einen Import ab, beendet der Helfer auch das Programm.

Docker- und Nix-Daemon laufen außerhalb des Namespaces und werden über ihre lokalen Sockets angesprochen. Für sie sorgen die Regeln des Offline-Modus: Container ohne Netz, Nix ohne Substituter.

Einige Distributionen (z. B. Ubuntu ab 24.04) schränken unprivilegierte User-Namespaces mit AppArmor ein. Dann meldet VisualDocDir, dass die Isolation nicht verfügbar ist – der Language Server in seiner Fehlerausgabe, die Standalone-Anwendung auf der Startseite, die Erweiterung als Warnung – und es gelten nur die Regeln des Offline-Modus. Freigeben lässt sich die Isolation mit einem AppArmor-Profil für die VisualDocDir-Programme oder systemweit mit `sysctl kernel.apparmor_restrict_unprivileged_userns=0`.
