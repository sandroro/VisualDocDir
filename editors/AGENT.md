# Editors (VS Code extension, web editor) – agent guide

See the root [AGENT.md](../AGENT.md) for global rules. Builds and imports
call Nix/Docker – read [tools/AGENT.md](../tools/AGENT.md) before touching
`build.ts` or `importer.ts`.

## Structure

- `editors/web` – ProseMirror editor (TypeScript, no framework). `npm run build`
  bundles it with esbuild into `editors/vscode/media/editor.js` (+ css).
  `npm test` rebuilds it first (the jsdom tests load the bundle); rebuild
  before packaging – the extension ships the bundle. The corpus tests need
  the submodule `external/DocDir` (`git submodule update --init`).
- `editors/web/src/source.ts` (+ `sourcelang.ts`, `sourcelib.ts`) – source
  editor of the standalone app (PLT-007) on CodeMirror 6, bundled into
  `media/source.js` (not in the VSIX). Its page and style are in
  `crates/vdd-app/src/server.rs` (`source_page`, `SOURCE_CSS`), its server
  side in `source.rs`. Only LF ends a line there (`lineSeparator`), so pasted
  CRLF must be converted (`clipboardInputFilter`).
- `editors/web/src/compare.ts` (COL-004): the one view for comparing Git
  states; every entry point calls `openCompare` with other presets. The
  server compares (`vdd/docDiff`), `difflib.ts` marks words in the rendered
  text, `textedit.ts` is the editor of one element. Changes go through
  `rpc.execute` like all others; while it is open, shortcuts reach only it.
- `editors/web/src/preview.ts` (PRV-001): structure and classes follow DocDir's
  HTML export, styled by its stylesheet (`editors/web/docdir/style.css`, a copy –
  never edit) in a shadow root; own rules only in `PREVIEW_CSS`. Its Markdown
  (also of the comparison) is read by `viewblocks.ts` like Pandoc does, not by
  the editor's `markdown.ts`; cases in `test/pandoc.json` (`UPDATE_PANDOC=1 npm test`).
- Colours only as `var(--vscode-…, <light>)`; a new one needs a dark value in
  `crates/vdd-app/src/theme.rs` (PLT-009, a test checks).
- `editors/web/src/layout.ts` (EDT-024) places the areas beside the text
  (outline, meta, relations, comments), `infopanel.ts` (EDT-023) fills the
  last three. A new area: entry in `setupAreas` (`main.ts`) and a dock in
  `defaultLayout`; stored layouts stay valid. The hosts only store the layout
  (`layout` message, `layout` in `load`).
- Commands and the panel take the fragment from `cursorIndex()` (`main.ts`),
  not from the ProseMirror selection: objects hold no text cursor.
- Undo runs in the order of the input (EDT-013): every executed plan is
  recorded in `plans` (`main.ts`) via `rpc.execute`; never execute plans
  around it.
- `editors/web/src/clipboard.ts` (EDT-022): copy/paste goes through `toDOM`/
  `parseDOM` of `schema.ts`; a new node, mark or attribute needs both, or it is
  lost on paste.
- `editors/vscode` – extension: `extension.ts` (commands), `editorPanel.ts`
  (webview host, message handling, RPC whitelist, plan execution with undo),
  `build.ts` (DocDir builds), `importer.ts` + `importlib.ts` (imports; pure
  helpers without `vscode` live in `importlib.ts` so they are unit-testable),
  `buildlog.ts`, `docdirView.ts`, `git.ts`, `plan.ts`, `codeLinks.ts` +
  `codelinklib.ts` (link search on `dd:` in source comments, TRC-006: quick
  pick over the server's completion items with a preview of `data.file`
  beside the editor; the client middleware keeps these items out of the
  suggest widget in source code; same rules as the Neovim `M.link`).

## Rules

- The webview talks to the host only via messages (`types.ts` ↔
  `EditorMessage` in `editorPanel.ts`); server requests go through the RPC
  whitelist `RPC_METHODS` – add new methods there.
- **Menus by scope** (EDT-020): the fragment menu (`features.fragmentMenuItems`)
  holds only fragment actions, grouped in submenus; document-wide actions go
  to `documentMenuItems`. Keep the toolbar compact (≤ 17 buttons); new
  commands go into a menu. Labels use DocDir terms (fragment, annotation,
  meta, `object.*`, placeholder, relation).
- **Shortcuts only via `keys.ts`** (EDT-019): add an action there (id,
  default, scope) and handle it in `runAction` (main.ts); never bind keys
  directly. Menus/tooltips show `keys.keyOf(id)`. The settings schema in
  package.json is generated from `keys.ts` – regenerate it when actions change.
- Global shortcuts run in the `globalKeys()` ProseMirror plugin **before**
  the text keymaps: `baseKeymap` binds Mod-Enter, Alt-ArrowUp/Down itself
  and would swallow them (the document listener only sees prevented events).
- **Never change attributes or text inside the editable ProseMirror DOM**
  (tooltips, labels): ProseMirror re-reads it and drops marks it cannot parse
  (lost links on hover). Put such UI outside (e.g. `.vdd-link-tip`) or in
  node views with `ignoreMutation`.
- **Source files link requirements in comments** (TRC-006): when a module
  implements a requirement, add `// dd:urn:uuid:<req>?rel=implement` to its
  header comment; `crates/vdd-core/tests/code_links.rs` checks they resolve.
- Imported content (`fragment.imported`) is read only: no editable Markdown,
  no structure menu; the host refuses plans on imported documents.
  `openOrigin` opens only `http(s)://` and `doors://` links.
- All user-facing strings: `vscode.l10n.t('English')` in the extension with
  German in `l10n/bundle.l10n.de.json` (key = runtime string, apostrophes
  unescaped); manifest strings via `%key%` in `package.nls.json` and
  `package.nls.de.json`; the web editor uses `t('English', 'Deutsch')`.
  Check coverage of `l10n.t` keys after adding strings.
- Settings never contain secrets (`context.secrets`).
- Files written for DocDir: UTF-8 + LF.

## Pitfalls

- `QuickPickItem.kind` is reserved (separator kind) – don't use `kind` as a
  custom field in quick pick items.
- Context menus pass `(uri, selectedUris)` to commands: validate arguments
  (`typeof stage === 'string'` …) instead of trusting positions.
- VS Code cannot show an icon on a context submenu; the "VisualDocDir"
  submenu label is the marker.
- jsdom tests: objects from the webview realm fail `assert.deepEqual`
  against test-realm literals – compare fields (`assert.equal(x.url, …)`).
- **Packaging via `scripts/package.mjs`** (vsce API, not the CLI):
  `npm run package` keeps README links relative (images from the installed
  extension, works offline – GitHub release); `npm run package:store` makes
  them absolute, pinned to the tag `v<version>` under `editors/vscode/`
  (Marketplace/Open VSX show the README from the VSIX; vsce's own guess
  `…/raw/HEAD/images/…` misses the subdirectory). Options `--target`,
  `--pre-release`, `--out`.
- `vsce package` warns about unbundled JS – expected; keep `test/**`, `src/**`
  out via `.vscodeignore`.
- Windows: `fs.chmodSync`/modes are mostly ignored; temporary credential
  directories must still be deleted in `finally`.
- Imports/builds are tested without VS Code by stubbing `vscode` with
  `Module._load` (see the e2e scripts described in tools/AGENT.md).

## Vim and Neovim (PLT-003)

- `editors/vim/nvim/visualdocdir.lua` (Neovim ≥ 0.10) and `editors/vim/vim/`
  (Vim + coc.nvim) only configure the language server and map `:Vdd…`
  commands to `workspace/executeCommand`; logic stays in the server.
- Link search (`M.link`, `:VddLink`, `InsertCharPre` on `dd:`) asks the
  server for `textDocument/completion` and shows the items with
  `vim.ui.select`; the server decides whether the cursor is in a comment.
- The Neovim applyEdit wrapper writes touched buffers with
  `fileformat=unix` (Neovim on Windows writes new files with CRLF otherwise).
- Neovim is installed on the dev machine (`C:/Program Files/Neovim/bin/nvim.exe`);
  test headless against a scratch git collection with `vim.wait` and
  `client:request_sync`. Reset fixtures with `git -c core.autocrlf=false checkout`.

## Tests

```sh
cd editors/web && npm run build && npm test     # needs cargo (uses `vdd document` for models)
cd editors/vscode && npm test                   # tsc + node --test test/*.test.mjs
```
