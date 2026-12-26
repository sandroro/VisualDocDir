# VisualDocDir – agent guide

Visual, Word-like editing of [DocDir](https://github.com/HENSOLDT-MDS-Division/DocDir)
documents (directory trees of fragments) for VS Code, later Vim, JetBrains and
a standalone app. DocDir does the real work (pipeline, checks, imports);
VisualDocDir edits the working tree and **connects** DocDir – it never
reimplements what DocDir provides.

This file holds what always applies. Read the area file before working there:

| Area | File | Read before … |
| --- | --- | --- |
| Rust core, CLI, language server | [crates/AGENT.md](crates/AGENT.md) | changing `crates/**` |
| VS Code extension, web editor | [editors/AGENT.md](editors/AGENT.md) | changing `editors/**` |
| DocDir documents (requirements, manual) | [doc/AGENT.md](doc/AGENT.md) | changing `doc/**` or anything a requirement describes |
| Nix, Docker, DocDir pipeline and importers, offline, CI and releases | [tools/AGENT.md](tools/AGENT.md) | builds, imports, `import.nix`, `build.ts`, `importer.ts`, `tools/**`, `flake.nix`, `.github/workflows/**` |

## Layout

```
crates/vdd-core   model, index, checks, plans (structure ops, imports)   → vdd-cli (`vdd`), vdd-lsp
crates/vdd-app    standalone app: core + LSP dispatch in process, web editor in a Tauri (WebView2) or Edge/Chromium window; build, imports, source editor
editors/web       ProseMirror editor, bundled into editors/vscode/media
editors/vscode    extension: language client, webview panel, build, import
editors/vim       Neovim (Lua) and Vim/coc.nvim configurations for vdd-lsp (PLT-003)
doc/VDDReq        requirements spec (DocDir document)   doc/VDDMan  manual → extension README
doc/VDDManApp, doc/VDDManVim  manuals of the standalone app and Vim/Neovim → crates/vdd-app/README.md, editors/vim/README.md
doc/VDDSchema*    generated schema docs                 schemas/    shipped RelaxNG meta schemas
templates/        document templates                    tools/      offline image/cache, Jira mock, DOORS sample, feature GIFs, app package, Neovim test
docdir.toml       documents of doc/ for DocDir: outputs, schemas, template (tools/docdir)
external/DocDir   DocDir (fork sandroro/DocDir) as git submodule (same commit as flake.lock, DOCDIR_COMMIT and .github/actions/docdir)
.github/workflows ci.yml (Linux, Windows, DocDir build), docs.yml (PDF/HTML of doc/), release.yml (tag v<version> → GitHub release), security.yml (NFR-008), docdir-update.yml (NFR-009)
.github/rulesets  rules of main, develop (Git Flow, required checks) and tags v*, applied by apply.sh
```

## Rules

- **Plans, not writes.** Core and server only *plan* changes (`Plan`: edits,
  renames, creates, deletes, lineage); the editor host executes them (undo,
  `git mv` for renames). Never write the working tree from the server.
- **Renames go through `git mv`**, also in your own changes to the repo.
- **UUIDs are identity.** Every fragment has `name.txt` (`urn:uuid:<v4>`).
  Never regenerate or copy one; new fragments get a fresh UUIDv4. Users see
  speaking names, never UUIDs.
- **Git Flow** (CONTRIBUTING.md, "Branches"): work on `feature/<topic>` from
  `develop`, pull request to `develop`, **squash merge only**. `main` holds
  releases and gets merge commits from `release/<version>` and
  `hotfix/<version>` only. Never push to `develop` or `main`.
- **Every release bumps the version** (on `release/*` or `hotfix/*`; features
  only add to `## Unveröffentlicht` in the CHANGELOG) in `Cargo.toml`, both `package.json`
  and both `package-lock.json` (lines 3 and 9), adds a `CHANGELOG.md` entry
  (German) and a VSIX `editors/vscode/visualdocdir-<version>.vsix`. Scheme
  since 26.1.0: `<major>.<minor>.<patch>` as the VS Code Marketplace wants
  it – an **odd minor is a pre-release** (26.3.x beta), an even minor a
  stable release (next: 26.4.0; 26.2 is skipped); no `-alpha.N`/`-beta.N` suffixes. A tag `v<version>` on
  `main` publishes the release (the workflow takes the notes from the
  CHANGELOG section `## <version> – …` and refuses a tag ≠ Cargo version).
- **Requirements first.** New behaviour gets or updates a requirement in
  `doc/VDDReq` and is described in the manual it concerns (`doc/VDDMan`, `VDDManApp`,
  `VDDManVim`); set `req:status` honestly
  (only `implemented` when fully done).
- **Commit only when asked** (or the user clearly agreed); work on a branch,
  not `main` or `develop`. Collaboration happens only via branches and pull requests.
- **No attribution lines in commit messages and pull requests**: no `Claude-Session:` or other
  session links, no `Co-Authored-By:` for AI tools, no "Generated with …" –
  even if the tool's defaults ask for them. Git's author/committer fields
  already name the tool. Squash merges collect the messages of all commits,
  so remove such lines there too.
- **Secrets never in settings, repo or logs** – VS Code secret store; to
  tools only as temporary files that are always deleted.
- **Air-gapped target network.** No telemetry, no runtime downloads; builds
  must work with the offline image or binary cache (see tools/AGENT.md).
- **Programs and URLs only through one place** (ENV-005): Rust uses
  `vdd_core::proc::{local, network, open}`, the extension `proc.ts`
  (`spawn`, `execFile`, `openExternal`); mark commands that need the
  network as `network`. `crates/vdd-core/tests/proc_guard.rs` fails on `Command::new`,
  `child_process`, `env.openExternal` or network modules anywhere else.
  The offline rules (ENV-006) live in `proc.rs` and `proclib.ts` – change
  both together.
- **Don't install software** without the user's approval.
- License GPL-3.0-or-later; user-facing text German with English fallback.

## Commands

Linux/macOS with Nix: `direnv allow` (or `nix develop`) gives Rust, clippy,
rust-analyzer and Node.js 22; `nix build` builds all packages (PLT-010),
`nix build .#visualdocdir` the Linux app (PLT-008), `nix build .#docs` the documents. One flake for all
(modules in `tools/nix/modules`); new collections get
`crates/vdd-core/src/collection.flake.lock`, not the root lock – after
changing DocDir or its nixpkgs in `flake.lock`, update it too (a test checks).

Windows dev machine, Git Bash. Prepend `export PATH="/c/Users/$USER/.cargo/bin:$PATH"`
(PowerShell: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"`).

```sh
cargo test --workspace && cargo clippy --workspace --all-targets   # must be clean
cargo run -q -p vdd-cli -- check doc                               # 0 errors, 0 warnings
(cd editors/web && npm run build && npm test)                      # editor bundle + jsdom tests
(cd editors/vscode && npm test)                                    # extension unit tests
nix build [.#vsix | .#visualdocdir-windows | .#docs …]              # everything or one package → result/ (PLT-010; Windows: nix.cmd in Docker)
# release: cargo build --release -p vdd-lsp; cp target/release/vdd-lsp.exe editors/vscode/server/
(cd editors/vscode && npm run package)                             # VSIX
node tools/licenses/generate.mjs        # after dependency changes (CI runs --check)
tools/security/check.sh workflows secrets   # Nix; `dependencies` needs api.osv.dev (NFR-008)
tools/linux-test/run.sh                 # Linux check in Docker (tests, clippy, Neovim; Linux server for the VSIX)
```

## Pitfalls that cost time before

- **Shell heredocs passed through the agent tool lose backslashes** and break
  on some quote mixes (`'\\'` → `'\'`, `\r` → CR, regex escapes). Write code
  and edit scripts with the Write/Edit tools; for multi-file edits write a
  Python script to the scratchpad and run it.
- **Never run `cargo fmt`** – the code base is not rustfmt-formatted; it
  rewrites dozens of files. Format by hand.
- `rm -rf` inside an opaque `sh -c` string is blocked by the safety check;
  avoid it in ad-hoc commands (product code may use it).
- Docker (Rancher Desktop) is often not running: `docker info` first, ask the
  user to start it.
