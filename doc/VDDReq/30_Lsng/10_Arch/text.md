VisualDocDir besteht aus einem gemeinsamen Kern und dünnen Editor-Integrationen:

Kern (`vdd-core`, Rust)
~ Liest und schreibt WorkingDirs verlustfrei, hält einen Index aller Fragmente, Aliase, Links und Relationen, führt die Prüfungen aus und berechnet Anzeigenamen und Labels.

Language Server (`vdd-lsp`, Rust)
~ Stellt den Kern über das Language Server Protocol (LSP) zur Verfügung (Vervollständigung, Hover, Gehe zu, Diagnosen, Umbenennen, Code-Aktionen) sowie über eigene Protokollerweiterungen für Struktur-Operationen und das Dokumentmodell des visuellen Editors.

Visueller Editor (`vdd-editor`, TypeScript, Webview)
~ Ein auf ProseMirror basierender Editor, der ein Dokument als fortlaufenden Text darstellt und jede Änderung über den Kern als Fragment-Operation in die WorkingDir schreibt. Er wird in VS Code, JetBrains (JCEF) und der Standalone-Anwendung (Tauri) identisch eingebettet.

Quelltext-Editor (TypeScript, Standalone-Anwendung)
~ Ein auf CodeMirror 6 basierender Editor für die Quelldateien; Anzeigenamen, Vervollständigung, Diagnosen und Sprungziele liefert der Language Server im Programm.

Build-Backend
~ Führt die echte DocDir-Pipeline über natives Nix oder einen Docker-Container aus.

Begründung der Sprachwahl: Rust liefert ein einzelnes statisches Binary je Plattform ohne Laufzeitumgebung (offline verteilbar), hohe Performance beim Indizieren großer WorkingDirs, Speichersicherheit und passt zum DocDir-Ökosystem, das selbst Rust-Werkzeuge enthält (`tree2dir`, `store-add-item-rust`).
Für die Oberfläche ist TypeScript mit Webview die einzige Technologie, die in VS Code, JetBrains und Tauri gleichermaßen läuft.
