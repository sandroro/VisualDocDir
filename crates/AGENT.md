# Rust crates – agent guide

`vdd-core` (library), `vdd-cli` (`vdd`), `vdd-lsp` (language server for all
editors), `vdd-app` (standalone app, PLT-004). See the root [AGENT.md](../AGENT.md) for global rules.

## Model

- `Workspace` loads WorkingDirs losslessly: fragments, content files
  (`text.md`, `text.txt`, `text.csv`, `text.row.csv`, `text.item.md`,
  `text.jira`, `reference.txt`, `object.*`), `meta.yaml`/`meta.json`,
  `alias.txt`, `type.txt`, `class.list`, `relations.list`/`.json`,
  annotations `@x` (fragment) / `@@x` (item), `fragment.yaml` (expanded,
  `generated`, `yaml_source`). Unknown files must survive every operation.
- `redo.target` / `*.prebuild.do` mark generated content (DocDir builds it).
- Discovery skips dot/`@` dirs, `template.json` dirs (templates) and
  `import.json` dirs (import frames). Imported WorkingDirs live in
  `.vdd/import/<alias>/workdir`; the LSP loads them as external roots
  (resolved, not checked); `DocFragment.imported`/`origin` drive read-only display.
- New directory names come from `alias_style::alias_in_style` with the
  document's style (`style_for`, default DocDir short forms, STR-013); never
  build aliases from titles by hand.
- Code links (TRC-006) live in an LSP index (`code_req.rs`), not in the
  `Workspace`: source files never trigger a workspace reload. Modules that
  implement a requirement carry `//! dd:urn:uuid:<req>?rel=implement`.
- Older Git states (traceability diff, TRC-010) are read with
  `git archive <rev>:<prefix>` **run from the repository top level** (from a
  subdirectory git restricts the archive again → empty tar) and extracted
  by the own tar reader `trace_diff::untar` into a temp dir that is always
  removed. Never check out or touch the working tree for this.
- Document comparison (COL-004): `doc_diff.rs` compares two states (commit,
  day or working tree), matched by URN; `doc_diff_report.rs` writes text and
  Markdown. A state's file list comes from Git (`ls-tree`, `ls-files`), so
  ignored build output and empty directories of the working tree never count
  as new. A new kind of fragment file belongs into `OWN_FILES` or it shows up
  as "further file".
- Fragments sorted by name (`REQ-001!` …, no number prefix) cannot be
  reordered: `plan_move` refuses a move that would not rename.
- Compare paths with `path_key` (normalized, case-insensitive on Windows).

- **Object formats (NFR-010)**: `objects.rs` holds the only list of
  `object.*` formats (extension, name, code block languages, template,
  envelope). A new diagram or image format of DocDir is one entry there, in
  the order of `default.do`; menus, file dialogs, export, conversion
  (`promote.rs`) and the web editor (`DocumentModel.object_types`) follow.
  Never name formats elsewhere – `tests/objects.rs` fails, also when DocDir
  gains a format. A new kind of element that is not an `object.*` file needs
  its own detection and storage in `promote.rs` (`ObjectKind`, `Body`) and
  `promote.ts`, and an update of STR-018.

- **DocDir version (CHK-005)**: `docdir.rs` finds the DocDir a build would
  take, in the order of `docdir.rs` (vdd-app) and `build.ts` – change all
  three together. A format that needs a newer DocDir names it in `since`
  (`objects.rs`); `docdir-releases.txt` maps commits to versions
  (`tools/docdir-update` adds the line).

- **Text traps**: `text_check.rs` is the one entry for problems and repair of a
  content file; `table_check.rs` (CHK-004) and `markdown_check.rs` (CHK-006)
  hold the rules. Check a Markdown rule with the Pandoc **and** HTML Tidy of
  DocDir (`tidy.conf`; an unknown tag ends the build): `nix build
  --inputs-from ./external/DocDir nixpkgs#html-tidy nixpkgs#pandoc`.
- **Table traps (CHK-004)**: `table_check.rs` finds what DocDir refuses or
  reads differently, with the repair. Add a new trap only after checking it
  with DocDir's own `csv2json` or Pandoc (options in
  `external/DocDir/pkgs/compile-workdir/lib/redo/docdir.bash`); Problems view,
  `vdd check`, quick fix and visual editor follow. `parse_csv` and
  `md_table.rs` have twins in `editors/web/src/tables.ts`.

## Writing operations

- Return a `Plan`; never touch the disk (except reading). Multiple edits of
  one file in one plan: prefer one whole-file edit (`edit(path, old, 0, len, new)`).
- New text files: `text_file(path, lf_text(...))` – always UTF-8 + LF
  (DocDir runs on Linux).
- Collection `flake.nix` is edited between markers `# vdd:documents:begin/end`
  and `# vdd:imports:begin/end`; `enable_imports` upgrades older collections.
  The collection lock is `include_str!("collection.flake.lock")` (DocDir and
  its nixpkgs only; `tests/ops.rs` keeps it in step with the root `flake.lock`); `nix/vdd-import.nix`
  is `include_str!("import.nix")` – changing them changes every new collection.
- Error strings are English and are translated in `vdd-lsp/src/ops_req.rs`
  (`localize_ops`); add a German mapping for every new user-facing error.
- Plans run through `transact` (NFR-002): `check_plan` validates against the
  current tree (simulated file system), `apply` journals every step and rolls
  back on error, `write_atomic` writes temp file + rename. Failure injection
  for tests: `VDD_FAIL_STEP=<n>`. The VS Code host calls `vdd/checkPlan`
  before executing a plan.
- **CSV captions (DocDir format):** after the rows a row of empty fields
  with the header's field count (`,,`), then the caption padded the same
  way (`Caption,,`). DocDir's CSV reader rejects rows of another length
  ("found record with 1 fields") – an empty line plus a single field is
  read by VisualDocDir but breaks the DocDir build.

## Language server

- New request: method in `ops_req.rs` (or `state.rs`), route in `lib.rs`
  (`"vdd/<name>" => …`), and – if the web editor calls it – the RPC whitelist
  in `editors/vscode/src/editorPanel.ts`.
- Structure commands for Vim/Neovim (PLT-003, `commands.rs`): code actions
  + `workspace/executeCommand` → plan → `workspace/applyEdit` (order edits,
  renames, creates, deletes, lineage); after the client's answer the server
  reloads and sends `window/showDocument`. VS Code passes
  `structureCommands: false`. Neovim announces `resourceOperations` but not
  `documentChanges`; text for new files uses range 0:0–1:0 (else Neovim
  writes an extra final newline). Test end to end with headless Neovim
  (`nvim --headless --clean -l script.lua`, see editors/AGENT.md).
- Diagnostics merge DocDir build messages (`build_diagnostics`, source
  `docdir-build`) with own checks.

## Standalone app (vdd-app)

- `host.rs` is the Rust port of `editorPanel.ts` (messages, RPC whitelist
  `RPC_METHODS`, plan execution with undo): **add new editor messages and RPC
  methods in both places.** Server requests go through `vdd_lsp::dispatch`.
- `server.rs`: own minimal HTTP server on 127.0.0.1 (token → HttpOnly cookie,
  Host/Origin checks, `/file` only inside the workspace with sandbox CSP).
  The cookie name carries the port (`vdd_token_<port>`): cookies are per
  host, so a second instance would otherwise lock out the first.
- Window: with feature `tauri` (`shell.rs`) a Tauri/WebView2 window per
  editor on the server URL (navigation only to the local origin, new windows
  for other documents, title follows the page); without it Edge/Chromium
  `--app=` with an own profile (`os.rs`). Host, server and editor are the same.
  On Linux Tauri uses WebKitGTK (Nix package from the root flake, modules in `tools/nix/modules`, PLT-008); resources
  are found next to the exe, one level up or in `../share/visualdocdir`.
- Building with `--features tauri` needs MinGW-w64 first in PATH (WinLibs
  POSIX MSVCRT via winget: `dlltool`, `windres`, `gcc`; Rust's self-contained
  MinGW lacks `as`/`windres`). The linker warns `.rsrc merge failure:
  multiple non-default manifests` – MinGW's `default-manifest.o` plus Tauri's;
  harmless (Tauri's common-controls manifest is effective, else the app
  would not start). `cargo test --workspace` does not build Tauri.
- Modules beyond the editor host: `docdir.rs` (build port of `build.ts`,
  background `Jobs` polled by the page every 1.5 s via `{type:'poll'}`),
  `buildlog.rs`, `importer.rs` (port of `importer.ts`), `secrets.rs` (OS
  secret store: Windows DPAPI via PowerShell over stdin/stdout, Linux
  `secret-tool`, macOS `security`), `source.rs` (source
  editor, PLT-007), `os.rs` (folder dialog, browser). Changes to build or
  import logic belong in **both** ports (Rust and `editors/vscode/src`).
- Headers: `Referrer-Policy: same-origin`, never `no-referrer` – with it
  Chromium sends `Origin: null` on form POSTs and the origin check refuses
  them ("Kein Zugang"/"not authorized").
- The DocDir view is served at `/docdir/<token>/<n>/…` with the token in the
  path: sandboxed pages (CSP `sandbox`) get no cookies.
- Imported documents (`.vdd/import/<name>/workdir/…`) build as flake
  attribute `<name>` (`docdir::build_alias`), not as their display alias.
  Data branches of collections without remote are `git+file://C:/…` inputs;
  Docker builds and imports replace them (`container_flake`), Nix in the
  container cannot parse them even when overridden.
- The release exe (windows-gnu, Tauri) links `WebView2Loader.dll`
  dynamically – it must ship next to the exe (`tools/app-package/package.sh`).
- WebView2 can be driven for tests with
  `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<n>` (CDP).
- Tests: `crates/vdd-app/tests/app.rs` (host messages and undo, server auth).

## Offline mode and isolation (ENV-005 to ENV-008)

- `vdd_core::proc` is the only place that starts programs: `check` applies
  the offline rules to the final command line (refuse, or add Docker/Nix
  options), `Cmd` strips proxy variables. `set_offline` is global – unit
  tests in the lib must not toggle it (tests run in parallel); use the
  separate binary `tests/proc_guard.rs`.
- `proc` hides the console window on Windows for every program whose output
  is redirected or read (PLT-011) and logs each start in `proc_log.rs` (page
  `/programs` of the app). The app has no console: a visible one takes the
  focus, and getting it back makes the page send `refresh`. So nothing that
  answers `refresh` or `update` may pile up requests.
- `proc::isolate_network` (Linux: `unshare` user + net namespace, `lo` up)
  must run while the process is single-threaded – before Tauri, the HTTP
  server or the LSP connection start threads. `vdd-lsp --isolated <prog>`
  runs one program isolated (used by the extension), `--check-isolation`
  exits 0 or 125. Ubuntu 24.04+ blocks it via
  `kernel.apparmor_restrict_unprivileged_userns` (CI sets it to 0).
- `tools/firewall/vdd-firewall.ps1` (Windows rules only for VisualDocDir
  exes) is tested in the Windows CI job, not locally.

## Dependencies and toolchain

- Windows GNU toolchain (`x86_64-pc-windows-gnu`, no MSVC). Avoid crates
  needing `dlltool`/C toolchains (e.g. `getrandom` → `new_urn` uses `RandomState`).
- The cargo registry cache is limited: new crates/features may not be
  available offline (`serde_json/preserve_order` failed on `foldhash`;
  an own ordered deserializer is used instead). Check before adding.
- `vdd-lsp` deliberately has few dependencies (no regex, no serde_yaml);
  use string parsing there.

## Tests

- `crates/vdd-core/tests/*.rs` work on temp dirs (`std::env::temp_dir()` +
  pid); `docdir_corpus.rs` runs against DocDir's own examples in the submodule.
- `docdir_build.rs` (NFR-003, opt-in): `VDD_DOCDIR_BUILD=1` edits every
  template and DocDir example with all structure ops and builds them with
  DocDir in Docker (`vdd-nix` volume, ~1 min warm); `=check` skips Docker,
  `VDD_DOCDIR_KEEP=1` keeps the collection. Run it after changing anything
  that writes content files.
- Code that only compiles on one OS (`#[cfg(windows)]`) must keep Linux
  clippy clean: `tools/linux-test/run.sh` and the CI run it.
- `tests/readme.rs` fails if a README generated from a manual or the schema docs
  are outdated – regenerate (see doc/AGENT.md), don't edit them.
- Clippy must be clean including tests (`--all-targets`).
