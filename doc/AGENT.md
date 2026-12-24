# DocDir documents in doc/ – agent guide

`doc/VDDReq` (requirements specification), `doc/VDDMan` (user manual of the
VS Code extension, source of its README), `doc/VDDManApp` and `doc/VDDManVim`
(what only holds for the standalone app or Vim/Neovim, sources of
`crates/vdd-app/README.md` and `editors/vim/README.md`), `doc/VDDSchema*` (generated schema docs). All are
DocDir WorkingDirs. `tools/docdir/VDDHandbuch` collects the manual and the
schema docs; `docdir.toml` builds it as document `VDDMan` (the text alone is
`VDDManText`), so every build of the manual has the schema docs as appendices. See the root [AGENT.md](../AGENT.md) for global rules.

## Editing

- **Edit in place, never regenerate.** Each fragment's `name.txt` URN is its
  identity and is referenced elsewhere (`dd:urn:uuid:…` links, relations).
  New fragments: new directory, fresh UUIDv4 in `name.txt`, `meta.yaml` with
  `date: YYYY-MM-DD`, content in `text.md`. Rename/move with `git mv`.
- **Directory names use DocDir short forms** (STR-013): first letter, then
  consonants (`Phsn`, `Ppln`, `AbbrvtnTbl`, `ErstSchrtt`); words of up to four
  letters and acronyms stay (`Meta`, `HTML`). `vdd check doc` reports
  deviations (`alias-style`); `vdd restyle <doc> --style short` shows the
  conversion. This holds for `doc/` and the shipped `templates/`.
- Directory names give the order (`10_…`, `20_…`); `!` suffix = DocDir
  `aliasScope = article`: the alias is unique in the whole article and
  becomes the link label, the PDF margin identifier and an ROI entry. Use it
  only on IDs (`STR-001!`, `SN-01!`), never on containers (a link to `40_Req!`
  would read "Req" instead of "§ 4"; check `alias-scope-container`).
  Requirements are `40_Req/<group>/<ID>!/` with `text.md` and
  `meta.yaml` (`type: requirement`, `shortText`, `req:status`, `req:priority`).
- `req:status` values (schema `schemas/req.meta.item.rnc`): draft, proposed,
  approved, implemented, verified, rejected, obsolete. Set `implemented`
  only when the whole requirement is fulfilled; partial work goes into the
  phase list (`50_Phsn`) and open points (`60_Offn`).
- Manual chapters link the requirements they describe in `relations.list`
  (`dd:urn:uuid:<req>?rel=describe`).
- No links to DocDir's own manuals (DD, DDMan) – they are not part of the
  workspace; mention where they are and how to build them instead.
- Text is German; Markdown as DocDir/Pandoc reads it.

## Generated files – regenerate, don't edit

```sh
cargo run -q -p vdd-cli -- export-md doc/VDDMan --context doc -o editors/vscode/README.md
cargo run -q -p vdd-cli -- export-md doc/VDDManApp --context doc -o crates/vdd-app/README.md
cargo run -q -p vdd-cli -- export-md doc/VDDManVim --context doc -o editors/vim/README.md
cargo run -q -p vdd-cli -- schema-doc doc          # doc/VDDSchema* from schemas/
cargo run -q -p vdd-cli -- check doc               # must report 0 errors, 0 warnings
```

`crates/vdd-core/tests/readme.rs` fails when a README or schema docs are outdated.

## Building with DocDir

`flake.nix` exposes `legacyPackages.x86_64-linux.doc.{VDDReq,VDDMan,VDDSchema*}.<stage>`
(html, pdf, full, list, log-annotations …). Build through the extension or
the Docker recipe in [tools/AGENT.md](../tools/AGENT.md); a real build is the
final check for new chapters (DocDir validates meta data against schemas).
