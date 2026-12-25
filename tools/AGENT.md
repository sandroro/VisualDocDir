# Nix, Docker and the DocDir pipeline – agent guide

Applies to builds (`editors/vscode/src/build.ts`), imports (`importer.ts`,
`crates/vdd-core/src/import.nix`), `flake.nix`, and the scripts in `tools/`
(`offline/`, `jira-mock/`, `doors-sample/`). See the root [AGENT.md](../AGENT.md).

## Environment

- No local Nix on the Windows dev machine (Linux/Nix: dev shell of
  the root flake, see the root AGENT.md). DocDir builds run in Docker image
  `nixos/nix` with the named store volume `vdd-nix:/nix` (warm store; VDDMan
  html ≈ 25 s). Engine: Rancher Desktop – often stopped, check `docker info`.
- `nixos/nix` has no `sed`/`getent`; it has `sh`, `tar`, `grep`, `xargs`, `curl`.
- Always pass `--extra-experimental-features 'nix-command flakes'` and in
  containers `--option sandbox false`.
- Git Bash + Docker: prefix `MSYS_NO_PATHCONV=1` and convert bind-mount
  paths with `cygpath -m`.
- Containers reach host services as `http://host.docker.internal:<port>`
  (works under Rancher without `--add-host`).

- DocDir's image (`image.rs`, `imagelib.ts`, change both together): entry
  point `docdir` → `--entrypoint sh`; never mount a volume at `/nix` (hides its
  tools); `/work` exists; no `tar`, `sed`; no substituters. DocDir and nixpkgs
  come from the image (`DOCDIR_FLAKE` in the wrapper, `/share/docdir/nixpkgs`).
  Documents of a `docdir.toml` build with `fromConfig`, so other inputs of the
  root flake (flake-parts …) are not needed.

## Windows working trees break DocDir – the build copies and fixes them

- **CRLF**: checkouts with `core.autocrlf` give `$'\r': command not found`
  in DocDir scripts → `normalizeLineEndings` on the staging copy.
- **Exec bits**: Windows bind mounts make every file executable; redo then
  runs `default.xml.attrs.do` directly (exit 255) → strip `x` from files
  without `#!` in the container.
- Building from the submodule (`--override-input docdir path:…`) changes
  hashes and forces full rebuilds → default is the locked flake input.
- Staging copy skips `.git`, `node_modules`, `target`, `out`, `server`,
  `result*`, `.vdd/build`, `*.vsix`.

## Flakes and inputs

- Every flake input must resolve even if unused: a missing `path:` input
  fails evaluation of *all* documents. Builds override each import input
  with its data or an empty directory (`flakeImports` + `--override-input`).
- `nix flake archive` in the offline scripts also archives the app inputs
  (nixos-26.11, flake-parts, import-tree – sources only); collections need
  only docdir and its nixpkgs.
- With overrides Nix prints "not writing modified lock file" – expected.
- `nix shell --inputs-from path:<dir> docdir#docdir.<tool>` runs DocDir
  tools with the collection's locked DocDir; use a minimal tool flake
  (`toolFlake`) + the collection `flake.lock`, so unrelated inputs don't
  need to resolve.
- Attribute paths: `legacyPackages.x86_64-linux.doc.<alias>.<stage>`;
  stages: html, html-one, pdf, full, list, log-annotations (`extraStages`).

## DocDir pitfalls (learned the hard way)

- `dd.jira.pipelineOverlay` **replaces** the stage list with its store
  stages → html/pdf vanish; re-append the old stages (`jiraStages` in
  `import.nix`).
- Jira meta (`jira:status` …) fails RelaxNG validation unless the document
  gets `schemas = [ (dd.json2rnc "jira" dd.import-jira.ddMetaJson) ]`.
- The Jira frame needs `text.md.in` and `@origin/meta.json.in` (filled by
  `mergeIssues` with `@@JQL@@`/`@@URL@@`) and `inputs.json` `{url, jql}` in the data.
- `gather-jira` uses `/rest/api/2/search` (removed in Jira Cloud); first
  progress line reports `total = maxResults + 1` before Jira answers.
- `import-doors` writes `kdm:*` meta but does not declare the namespace →
  the WorkingDir root needs `default.xml.attrs.do` declaring `xmlns:kdm`
  (and every `metaAttr` namespace), like `dd.doors.buildMetaXmlAttrs`.
- `docdir-import-doors` only works **inside its derivation** (its wrapper
  lacks `jq` with the DOORS plugin and `tree2dir`) → convert via the
  collection attribute `doc.<alias>.workdir`, not via `nix shell`.
- `doors-unrtf` crashes on non-RTF text; DOORS attributes are RTF, empty
  ones `null`. `kdm:issue` must match `xx.xx`, `language` `en_US|de_DE`.
- `import-doors` output has `meta.json.<n>` parts + `redo.target`; DocDir
  merges them when building. The display copy merges them itself
  (`prepareDoorsDisplay`).
- `gather-doors` needs a DOORS client (`wine-doors` from the DOORS
  installer, X server via `xvfb-run`); normally DocDir's gather service
  provides the `data/doors-*` branch and VisualDocDir only fetches it.

## PDF and HTML of doc/ (DOC-006)

- `docdir.toml` lists the documents; `tools/docdir/vdd.tex` (ConTeXt, title
  page, header, footer), `vdd-pdf.xslt` and `vdd-html.xslt` (requirement
  heads, title page variables, HTML page) are the template.
  `.github/workflows/docs.yml` builds it with the action `sandroro/DocDir`
  (pinned in `.github/actions/docdir`), artifact `documents`. A new document under `doc/` needs an entry.
- Same build locally, without Nix and without network:
  `docker run --rm --network none -v "$PWD:/work" ghcr.io/sandroro/docdir:v1.1.0 build --out dist/docs`.
- **Updating DocDir** changes together: `external/DocDir`, `flake.nix` +
  `flake.lock`, `collection.flake.lock`, `DOCDIR_COMMIT`, commit and
  image digest in `.github/actions/docdir` (tests/ops.rs checks) and
  `schemas/docdir`, `editors/web/docdir` (stylesheet of the preview). `.github/workflows/docdir-update.yml` does it for each
  release of the fork and opens a pull request (NFR-009); a new place that
  names the version goes into `PINS` of `tools/docdir-update/update.mjs`.
  By hand on a clean tree: `node tools/docdir-update/update.mjs prepare <dir>`
  (Nix, `gh`; `SKIP_WAIT=true` without the waiting period), changes stay staged.
  A release without a valid attestation of its image is refused (v1.0.0 has none).
  The job with write access never runs Nix or code of DocDir – keep it so.
  If `tests/objects.rs` fails on that pull request, the release brings a new
  `object.*` format: add it to `crates/vdd-core/src/objects.rs` (NFR-010).

## Offline (air-gapped)

- `tools/offline/make-image.sh` → image `visualdocdir/docdir-nix:<docdir12>`
  (works with `--network none`); `docker commit` LABEL values need quoting;
  copy the store with `cp -an` (busy files).
- `tools/offline/export-store.sh` → binary cache. A file cache alone is not
  enough: DocDir's `runCommandLocal` helpers are never substituted → import
  with `nix copy --all --from file://… --no-check-sigs` first, and override
  flake inputs with the exported `tarball+file://…/inputs/{docdir,nixpkgs}.tar.gz`.
- Large local artifacts live in `.vdd/offline*` (git-ignored).

## Feature GIFs (DOC-004)

- `node tools/feature-gifs/record.mjs [scene…]` (needs `cargo build -p
  vdd-app` and the editor bundle): builds the sample collection in a temp
  git repo, starts `vdd-app --no-window`, drives headless Edge over CDP
  (`cdp.mjs`, Node 22 global WebSocket) and writes
  `editors/vscode/images/features/<id>.gif` plus the poster `object.png`
  next to each `animation.txt` in doc/; then regenerate the READMEs.
- The recorder keeps every step and caption for at least 1.2 s before the next
  click, drag or shortcut (`STEP` in `record.mjs`, DOC-004); scenes only add
  `hold` for more.
- Linux without Edge: `BROWSER=<chromium>`; as root a wrapper that passes
  `--no-sandbox`.
- Scenes in `scenes.mjs`; PNG/GIF codecs in `gif.mjs` (no dependencies).
- Temp paths are masked as `C:\Projekte` – the GIFs must never show user
  names or local paths. Check a few frames (PIL) after recording.
- Scenes reveal real bugs (swallowed shortcuts, no-op moves): fix the
  product, don't work around it in the scene.
- Scene `code` (DOC-005) records the standalone source editor
  (`/source?path=…`) on `src/notbremsung.c` of the sample; `r.click` takes
  the first match – tag other elements first (`data-gif`) to click them.

## Standalone package

- `tools/app-package/package-linux.sh` (Linux, needs `libwebkit2gtk-4.1-dev`
  and `npm ci` in `editors/web`) → `dist/VisualDocDir-<v>-linux-x64.tar.gz`,
  laid out like an install prefix (`bin/visualdocdir` launcher → `vdd-app`,
  `share/visualdocdir/…`, desktop entry); `VDD_LSP` = prebuilt server.
- `tools/app-package/package.sh` (Git Bash, repo root) → `dist/VisualDocDir-<v>-windows-x64/`
  and a zip: Tauri release exe, `WebView2Loader.dll`, `media/`, `templates/`,
  `vdd-lsp.exe` and `vim/` (Vim/Neovim configurations).
  Needs MinGW-w64 (WinLibs via winget) – see crates/AGENT.md.
- End-to-end test of the app without a window: `vdd-app <dir> --no-window
  --port N --token T` with `VDD_APP_CONFIG=<scratch dir>` (own settings and
  secrets), drive headless Edge over CDP; stop only your own process (by
  port and exe path).

## Linux package with Nix (PLT-008)

- The root `flake.nix` is flake-parts in the **dendritic pattern**: it only
  declares inputs (docdir, nixos-26.11, flake-parts, import-tree) and
  imports every file of `tools/nix/modules/` with import-tree. Two nixpkgs:
  the documents (`docs.nix`) build with `docdir/nixpkgs` like every
  collection, app and dev shell with nixos-26.11. The lock of new
  collections is `crates/vdd-core/src/collection.flake.lock` (docdir and its
  nixpkgs only), kept in step with the root lock by `tests/ops.rs`. One file per feature,
  each a flake-parts module: `flake-parts.nix` (systems, `flake.modules`),
  `source.nix` (options `visualdocdir.{src,version}` shared by the others –
  no `specialArgs`), `editor.nix` (bundle via `importNpmLock`),
  `visualdocdir.nix` (`visualdocdir`, `visualdocdir-browser`,
  `modules.nixos.visualdocdir`, `modules.homeManager.visualdocdir`),
  `devshell.nix`, `docs.nix` (reads `docdir.toml`; `legacyPackages.x86_64-linux.doc.*`,
  `VDDReq-html` …). A new feature is a new file; helpers that are not modules
  go under a `_`-prefixed path (import-tree skips them).
- Crates from `Cargo.lock`, npm packages from `package-lock.json` – no
  hashes to update. Sources come from `../../..` (fileset; `*.md` of
  `crates/` excluded): build as git flake (`.`, new files must be
  `git add`ed), not as `path:` (that copies `target/` and `node_modules`).
- Resources live in `share/visualdocdir/{media,templates,vim}`
  (`vdd_app::resource_dir`). The CI job `nix` builds both variants and
  starts the server.

## Everything with `nix build` (PLT-010)

- `default.nix` collects all packages under their release names (`result/*.vsix`,
  `store/`, `*.zip`, `vdd-lsp-*`, `linux/`); `nix run .` stays the Linux app
  (`apps.default`). Documents are a build of their own, `.#docs` (`docs.nix`).
- `servers.nix` cross compiles `vdd-lsp-linux` (static, musl),
  `vdd-lsp-windows` and `vdd-app-windows` (MinGW-w64, msvcrt); `vsix.nix`
  (`vsix`, `vsix-store`) and `windows.nix` (`visualdocdir-windows`) package
  them – all on x86_64-linux only.
- `vsix.nix` takes only tracked files of `editors/vscode` (`gitTracked`) and
  replaces the prepublish build of `../web` by the package `visualdocdir-editor`.
- **Signing comes after the build**: `tools/release/sign-packages.ps1 <result>
  <new folder>` replaces the programs in zip and VSIX by signed ones
  (`sign.ps1`, on Windows). Never bring a secret into a Nix build: the store
  is readable for everyone.
- Windows: `nix.cmd` → Git's bash → `tools/nix/nix.sh` → Docker `nixos/nix`
  with `vdd-nix`. `build` copies the result into `result*/` as real files.
  Test with a stand-in for docker: `tools/nix/nix.test.ps1` (CI, Windows).
- Docker builds without the Nix sandbox, so the build directory differs.
  `servers.nix` maps it to `/build` (`--remap-path-prefix`), else rustc
  writes it into the programs. Check that both ways stay byte-identical:
  `nix build .#vsix --rebuild --option sandbox false` (fails on a difference).
  The Windows app still differs: `env!("CARGO_MANIFEST_DIR")` and Tauri.
- Not with Nix: the Linux tar.gz of a release (`package-linux.sh` on
  ubuntu-22.04) – programs from Nix need the Nix store. `package.sh` builds
  the Windows app on Windows without Nix; keep its layout and `windows.nix` in step.

## Neovim test (PLT-003)

- `tools/vim-test/run.sh [nvim] [vdd-lsp]` builds a scratch collection,
  runs headless Neovim with `editors/vim/nvim/visualdocdir.lua` and every
  `:Vdd…` command (incl. the `dd:` link search in a C file), and checks order,
  texts, lineage and LF line endings.

## Testing imports without Jira/DOORS

- Jira: `node tools/jira-mock/server.mjs` (Basic `tester`/`secret`, token
  `token-123`, `JIRA_TLS=<dir>` for HTTPS with client certificates; create a
  test CA with `openssl` in Git Bash).
- DOORS: `node tools/doors-sample/make-sample.mjs <dir>`; simulate DocDir's
  gather service by committing it as branch `data/doors-<name>` (plumbing:
  temporary `GIT_INDEX_FILE`, `write-tree`, `commit-tree`, `update-ref`).
- End-to-end without VS Code: stub `vscode` via `Module._load` and call
  `runImport`/`build` from `editors/vscode/out` against a scratch collection
  (git repo) with Docker running. Check that no `vdd-import-*` temp dirs remain.

## Linux check (PLT-005)

- `tools/linux-test/run.sh` (Docker, `rust:1-alpine`) clones the **committed**
  state (commit first!), runs tests, clippy, `vdd check doc` and the Neovim
  test, and copies the static server to `editors/vscode/server/vdd-lsp`
  (shipped in the VSIX next to `vdd-lsp.exe`). Volumes `vdd-cargo`,
  `vdd-linux-target`. The container has no Secret Service: tests that store
  secrets are Windows-only there.

## Licenses, CI and releases (NFR-006, NFR-007)

- `node tools/licenses/generate.mjs` writes `THIRD_PARTY_LICENSES.txt` from
  `cargo metadata --offline` (windows-gnu and linux-gnu with all features,
  linux-musl with default features) and the npm lock files (no dev). `--check` in CI; needs
  all crates fetched (`cargo fetch`) and `npm ci` in both editor packages.
  The VSIX gets `LICENSE` + the file via `npm run build:legal`, the app
  packages via `package.sh` / `package-linux.sh`.
- `.github/workflows/ci.yml`: Linux (tests, clippy `-D warnings`, `vdd check
  doc`, web/extension tests, license check, Neovim test with a pinned version and checksum), DocDir
  build (PRs, develop and main only), Windows (GNU toolchain, MinGW from MSYS2 as
  `MINGW_BIN` for `package.sh`, tests, VSIX + zip as artifacts).
- `.github/workflows/security.yml` (NFR-008) runs `tools/security/check.sh`:
  actionlint, zizmor (pedantic), gitleaks over the history, osv-scanner over
  `Cargo.lock` and `package-lock.json`, with the tools of the flake's nixpkgs.
  Rules for workflows: actions pinned to a commit with the version as
  comment, `permissions: {}` at the top and named rights with a reason per
  job, `persist-credentials: false`, `${{ }}` values only through `env`, no
  caches in `release.yml`. Accept a vulnerability only with a reason in
  `osv-scanner.toml`. A job that is a required check is listed by its name
  in `.github/rulesets/*.json`.
- Dependencies: Dependabot (`.github/dependabot.yml`) proposes updates seven
  days after their release; by hand the same: `npm install --before=<date>`.
  GitHub reads this file and the weekly schedule from the default branch only.
- `.github/workflows/release.yml` on tag `v*`: `nix build` (Linux) → signing,
  test certificate and start of the programs on Windows
  (`tools/release/{sign-packages,sign-packages.test,smoke}.ps1`), Linux app
  tar.gz (`package-linux.sh` on ubuntu-22.04, smoke test of the unpacked archive) → `gh release create`
  with `SHA256SUMS.txt`, notes from the CHANGELOG, `--prerelease` for odd minor
  versions (26.1.x). **Dry run**: a branch push that changes the workflow or
  `tools/{app-package,nix,release}/**`, or `workflow_dispatch` (only once the workflow is
  on `main`), builds everything and uploads `dry-run-release` without
  publishing; the version comes from `Cargo.toml`. Run it before every
  first tag of a changed release process. **Publish without local git**:
  `workflow_dispatch` on `main` with input `publish` creates the tag
  `v<Cargo version>` on the built commit (refused if it exists) and the
  release – a tag created by the workflow token starts no second run.
- **Stores**: `nix build` also makes one VSIX per platform (`.#vsix-store`,
  `package.mjs --store`; win32-x64, linux-x64, alpine-x64 with the static
  musl server; README images pinned to `v<version>`); job `store` publishes
  them with `vsce` (secret `VSCE_PAT`, Azure DevOps PAT *Marketplace →
  Manage*) and `ovsx` (`OVSX_PAT`), `--skip-duplicate`, pre-release from the
  package. `tools/release/stores.mjs` uploads one platform after the other,
  Windows first, and waits until each is public: "Published" of `vsce` and `ovsx`
  only means uploaded (26.1.1: only alpine-x64 appeared). `node tools/release/stores.mjs
  check <version>` shows what users can install. Dry run: `verify-pat` only. Missing secret → warning, store skipped.
- Signing by SignPath ([CODE_SIGNING.md](../CODE_SIGNING.md)): job `signpath`,
  on with the variable `SIGNPATH_ORGANIZATION_ID`; sends only our two programs
  and `sign-packages.ps1 -Programs` puts them into the packages. The job always
  runs and decides in its steps – a skipped job would skip the release too.
  Untested against SignPath itself until the project is accepted. SignPath
  wants product name and version in each program: `vdd-lsp.exe` has them only
  with the feature `vdd-lsp/resources` (Nix build), which needs `windres`.
- Signing with a PFX: `tools/release/sign.ps1` (Authenticode via
  `Set-AuthenticodeSignature`) loads the PFX from the secrets
  `WINDOWS_CERT_PFX` (base64) / `WINDOWS_CERT_PASSWORD` in memory only;
  without them it warns and the release is unsigned. Test locally with a
  throwaway self-signed PFX from `openssl` and `WINDOWS_CERT_ALLOW_UNTRUSTED=1`
  – never import test certificates into the user's certificate store.
- GitHub artifact attestations need a public repository (or GitHub
  Enterprise Cloud); while the repository is private they are not available.
