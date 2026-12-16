Die kanonische Form eines DocDir-Links ist `docdir:///<urn>/<record type>?rev=<sha256>&rel=<typ>&view=<view>`.
Die Kurzform `dd:<urn>` (bzw. `dd/<urn>`) wird beim Übersetzen auf `docdir:///<urn>/fragment` normalisiert.

In Markdown werden Links als Referenzlinks geschrieben, z. B. `[][Label]` mit `[Label]: dd:urn:uuid:…?rel=see`.
Ein Link ohne Linktext erhält beim Rendern automatisch eine Beschriftung (`[DOK] § 3.5`, `Figure 3`, `T3-1`) aus Dokument-Alias und DocDir-Index.
