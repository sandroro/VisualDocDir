VisualDocDir muss unter einer zur GPLv3 von DocDir kompatiblen Lizenz stehen (GPL-3.0-or-later); eingesetzte Fremdbibliotheken müssen dazu kompatibel sein.

Die Lizenzen aller mitgelieferten Fremdkomponenten (Rust-Crates und npm-Pakete) stehen in `THIRD_PARTY_LICENSES.txt`, das in VSIX und Standalone-Paket enthalten ist; `tools/licenses/generate.mjs` erzeugt die Datei, die CI prüft, dass sie aktuell ist.
