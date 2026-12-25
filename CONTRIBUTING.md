# Contributing to VisualDocDir

Thank you for helping! Contributions of every size are welcome: bug
reports, ideas, documentation fixes, templates, code. Issues and pull
requests may be written in **English or German** (*Beiträge gerne auch auf
Deutsch*).

By participating you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).
Please report security problems privately as described in
[SECURITY.md](SECURITY.md), not in public issues.

## Reporting bugs and proposing features

- Search the [issues](https://github.com/sandroro/VisualDocDir/issues) first.
- Use the issue forms. For bugs, give the VisualDocDir version, the editor
  (VS Code, Vim/Neovim, standalone app), the operating system and the
  smallest DocDir tree that shows the problem. **Do not attach confidential
  documents** – a reduced example is enough.
- Larger changes: open an issue first so we can agree on the approach
  before you invest time.

## Development setup

```sh
git clone --recurse-submodules https://github.com/sandroro/VisualDocDir.git
cd VisualDocDir
```

- **Nix (Linux, macOS):** `direnv allow` or `nix develop` gives Rust,
  clippy, rust-analyzer and Node.js 22.
- **Without Nix:** Rust stable and Node.js 22. Windows uses the GNU
  toolchain (`x86_64-pc-windows-gnu`).
- Building DocDir outputs (PDF/HTML) needs Nix or Docker; most work does not.

Checks that must pass before a pull request (the CI runs them, too):

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -q -p vdd-cli -- check doc                 # 0 errors, 0 warnings
(cd editors/web && npm ci && npm test)
(cd editors/vscode && npm ci && npm test)
node tools/licenses/generate.mjs --check             # after dependency changes: run without --check
tools/security/check.sh                              # needs Nix; after changes of workflows or dependencies
```

## How the code is organised

Start with [AGENT.md](AGENT.md): it holds the rules that always apply and
points to one guide per area – [crates/AGENT.md](crates/AGENT.md) (Rust
core, language server, standalone app), [editors/AGENT.md](editors/AGENT.md)
(web editor, VS Code, Vim), [doc/AGENT.md](doc/AGENT.md) (requirements and
manual) and [tools/AGENT.md](tools/AGENT.md) (Nix, Docker, offline, CI,
releases). They are written for human contributors and coding assistants
alike.

The most important rules:

- **Plans, not writes.** The core and the language server only *plan*
  changes; the editor host executes them with undo and `git mv`.
- **UUIDs are identity.** Every fragment has a `name.txt` with a
  `urn:uuid:` v4. Never copy or regenerate one; new fragments get a fresh UUID.
- **Requirements first.** New behaviour gets or updates a requirement in
  `doc/VDDReq` and is described in the manual it concerns: `doc/VDDMan` (VS Code,
  visual editor), `doc/VDDManApp` (standalone app) or `doc/VDDManVim`. The
  READMEs are generated from the manuals – edit the manual, then run
  `cargo run -q -p vdd-cli -- export-md doc/VDDMan --context doc -o editors/vscode/README.md`
  (the others: [doc/AGENT.md](doc/AGENT.md)).
- **Air-gapped target networks.** No telemetry and no downloads at
  runtime. External programs and URLs go through one place only
  (`vdd_core::proc`, `editors/vscode/src/proc.ts`); a test enforces it.
- **User-facing text** is German with English fallback
  (`t('English', 'Deutsch')` in the web editor, `vscode.l10n` in the
  extension). Code, comments and commit messages may be English or German.
- **Formatting:** do not run `cargo fmt` – the code base is formatted by
  hand. Keep the style of the surrounding code.
- **Secrets** never go into settings, the repository or logs.

## Packaging the VS Code extension

The VSIX ships the language server next to the extension
(`editors/vscode/server/`). Releases contain both servers; for a local
package one is enough.

With Nix, one command in the repository root builds everything – no Rust,
Node.js or MinGW needed:

```sh
nix build                                       # everything into result/
nix build .#vsix                                # only the extension
code --install-extension result/visualdocdir-<version>.vsix --force
```

| `nix build …` | Result |
| --- | --- |
| (nothing) | all packages below: `*.vsix`, `store/`, `*-windows-x64.zip`, `vdd-lsp-*`, `linux/` |
| `.#vsix`, `.#vsix-store` | extension with both servers; one package per platform for the stores |
| `.#visualdocdir-windows` | standalone app for Windows (zip) |
| `.#visualdocdir`, `.#visualdocdir-browser` | standalone app for Linux |
| `.#vdd-lsp-windows`, `.#vdd-lsp-linux` | language server |
| `.#docs` | all documents as PDF and HTML |

**Windows:** Nix does not run on Windows itself. `nix.cmd` in the repository
root runs the same commands in Docker, which must be running: `nix build` in
cmd, `.\nix build` in PowerShell, `tools/nix/nix.sh build` in Git Bash. The
Nix store lives in the volume `vdd-nix`, so only the first run takes long.
In WSL with Nix installed, use `nix build` directly.

Afterwards run "Developer: Reload Window" in VS Code. `--force` replaces an
installed extension with the same version. Nix builds the files git knows
(`git add` new ones). `cargo build` and `cargo test` do not change the
installed extension.

**Signing** is a step after the build, on Windows, with the certificate in
the environment (see `tools/release/sign.ps1`):

```sh
pwsh -File tools/release/sign-packages.ps1 result signed
```

Releases can be signed by SignPath instead, see [CODE_SIGNING.md](CODE_SIGNING.md).

Without Nix and Docker on Linux:

```sh
cargo build --release -p vdd-lsp
(cd editors/web && npm ci && npm test)          # also builds the editor bundle
cd editors/vscode
npm ci
mkdir -p server && cp ../../target/release/vdd-lsp server/
npm run package                                 # visualdocdir-<version>.vsix
code --install-extension visualdocdir-<version>.vsix
```

Windows (Git Bash, GNU toolchain): the same steps with
`cp ../../target/release/vdd-lsp.exe server/`.

`npm run package` keeps the README's image links relative, so the extension
page works offline. `npm run package:store` builds the VSIX for the VS Code
Marketplace and Open VSX: links point to the release tag `v<version>` on
GitHub (options `--target <platform>`, `--pre-release`, `--out <file>`).

## Branches (Git Flow)

| Branch | From | Into | Merge |
| --- | --- | --- | --- |
| `feature/<topic>`, `bugfix/<topic>` | `develop` | `develop` | squash |
| `release/<version>` | `develop` | `main`, then `develop` | merge commit, then squash |
| `hotfix/<version>` | `main` | `main`, then `develop` | merge commit, then squash |

- `develop` is the state of the next version. It changes by pull request
  only, **squash merge only**: one commit per pull request, its title is the
  commit message.
- `main` holds the published versions. It changes by pull request from
  `release/*` or `hotfix/*` only, with a merge commit; the CI refuses other
  branches.
- The rules are stored in [.github/rulesets](.github/rulesets) and applied to
  the repository with `.github/rulesets/apply.sh`: pull requests, required
  checks, and release tags `v*` that nobody can move or delete. The names of
  the required checks are the job names of the workflows – rename both together.

Release:

1. `git switch -c release/26.1.1 origin/develop`, then
   `git merge origin/main`. A squash into `develop` does not record that
   the last release came back; this merge does, and avoids conflicts later.
2. Bump the version, rename the section `## Unveröffentlicht` of the
   CHANGELOG to `## <version> – <date>`; from now on only fixes.
3. Pull request to `main`, merge commit, then publish (see below).
4. Pull request of the same branch to `develop`, squash. Do not delete the
   branch before.

A hotfix runs the same way from `main`, without step 1's merge.

## Pull requests

1. Fork the repository and create a branch `feature/<topic>` from `develop`;
   the target of the pull request is `develop`.
2. Keep a pull request focused on one topic; add or update tests.
3. Update `doc/VDDReq`/`doc/VDDMan` when behaviour changes and regenerate
   the README of the manual.
4. Add a line to the section `## Unveröffentlicht` of [CHANGELOG.md](CHANGELOG.md)
   (German is preferred; English is fine – maintainers may translate).
5. Make sure the checks above pass and describe *what* and *why* in the
   pull request template.

Maintainers bump the version and publish releases (tag `v<version>` on
`main`, or a manual start of the Release workflow on `main` with *publish*
checked, which creates the tag; the same run publishes to the VS Code
Marketplace and Open VSX; see [tools/AGENT.md](tools/AGENT.md)); contributors do not need to.

## License of contributions

VisualDocDir is licensed under GPL-3.0-or-later. By submitting a
contribution you agree that it is licensed under the same terms
("inbound = outbound") and that you have the right to submit it. Please
do not submit code you copied from sources with an incompatible license.
