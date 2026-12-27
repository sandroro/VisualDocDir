<p align="center"><img src="assets/icon/visualdocdir-icon-128.png" alt="VisualDocDir" width="96"></p>

# VisualDocDir

[![CI](https://github.com/sandroro/VisualDocDir/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/sandroro/VisualDocDir/actions/workflows/ci.yml)
[![Security](https://github.com/sandroro/VisualDocDir/actions/workflows/security.yml/badge.svg?branch=main)](https://github.com/sandroro/VisualDocDir/actions/workflows/security.yml)
[![Documents](https://github.com/sandroro/VisualDocDir/actions/workflows/docs.yml/badge.svg?branch=main)](https://github.com/sandroro/VisualDocDir/actions/workflows/docs.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](LICENSE)

Visual, Word-like editing of [DocDir](https://github.com/HENSOLDT-MDS-Division/DocDir)
documents – for VS Code, Vim/Neovim and as a standalone app for Windows and Linux.

DocDir stores a document as a directory tree of small fragments (text,
tables, images, requirements, test cases) and builds PDF and HTML from it
with Nix. VisualDocDir shows such a tree as one continuous document with
numbering, links and traceability, and turns every edit back into ordinary
files and `git mv` renames. DocDir keeps doing the real work (pipeline,
checks, imports); VisualDocDir connects it and never reimplements it.

> **Status: beta.** The file format is DocDir's own, so your documents stay
> plain DocDir working directories at any time. Expect rough edges in the
> editor; please [report them](https://github.com/sandroro/VisualDocDir/issues).

> **Language.** The user interface, the manual and the requirements are
> German (with English fallback for the interface). Issues and pull requests
> are welcome in English or German. *Deutsch: Handbuch und Oberfläche sind
> deutsch; Issues und Beiträge gerne auf Deutsch oder Englisch.*

## Features

- **Visual editor**: a document as continuous text with DocDir's numbering;
  insert, move and delete sections, texts, tables and images without
  creating directories by hand. A create dialog asks for name, ID and
  metadata; fragment types are freely configurable (`.vdd/types`).
- **Speaking names instead of UUIDs**: links, relations and references show
  the name of their target, in the visual and in the text editor.
- **Traceability**: relation graph, trace matrix, coverage and impact
  analysis across all documents of a collection; source code links (`dd:`
  in comments).
- **Change comparison**: what is new, deleted, changed or moved between two
  commits, tags, branches or days, element by element, inline or side by
  side; also as `vdd diff`.
- **DocDir checks while typing**: names, aliases, contents, links,
  revisions, metadata against the schemas, and Markdown that DocDir rejects
  or reads differently, with a repair button.
- **Suggestions**: missing captions, IDs that are no links, incomplete
  requirements, tables within the text, very long texts; each rule can be
  switched off.
- **Safe structure operations**: every change is a plan that the editor
  executes with undo and `git mv`; deleting asks what to do with links,
  swapping IDs shows every mention first.
- **Jira and DOORS import** through DocDir, read-only display with a link
  to the source.
- **Air-gapped by design**: no telemetry, no downloads at runtime; offline
  build image and binary cache for networks without internet access.

The manuals (German) are generated from DocDir documents:
[VS Code extension and visual editor](editors/vscode/README.md)
([`doc/VDDMan`](doc/VDDMan)), [standalone app](crates/vdd-app/README.md)
([`doc/VDDManApp`](doc/VDDManApp)) and [Vim/Neovim](editors/vim/README.md)
([`doc/VDDManVim`](doc/VDDManVim)). The
requirements specification is [`doc/VDDReq`](doc/VDDReq).

## Install

Every release on [GitHub Releases](https://github.com/sandroro/VisualDocDir/releases) contains:

| File | Contents |
| --- | --- |
| `visualdocdir-<version>.vsix` | VS Code extension with language servers for Windows and Linux |
| `VisualDocDir-<version>-windows-x64.zip` | standalone app for Windows |
| `VisualDocDir-<version>-linux-x64.tar.gz` | standalone app for Linux (x86_64, WebKitGTK 4.1) |
| `vdd-lsp-<version>-…` | the language server alone, e.g. for Vim/Neovim |
| `SHA256SUMS.txt`, `THIRD_PARTY_LICENSES.txt` | checksums, licenses of bundled components |

```sh
code --install-extension visualdocdir-<version>.vsix
```

With internet access, install the extension from the
[VS Code Marketplace](https://marketplace.visualstudio.com/items?itemName=visualdocdir.visualdocdir)
or [Open VSX](https://open-vsx.org/extension/visualdocdir/visualdocdir)
(betas are pre-releases there).

**Linux standalone app.** The archive is laid out like an installation
prefix (`bin/`, `share/`). It needs WebKitGTK 4.1 (Debian/Ubuntu:
`libwebkit2gtk-4.1-0`; Fedora: `webkit2gtk4.1`):

```sh
tar -xzf VisualDocDir-<version>-linux-x64.tar.gz -C ~/.local --strip-components=1
visualdocdir ~/path/to/collection
```

**Nix.** `nix run github:sandroro/VisualDocDir -- <folder>` starts the app;
the flake also provides `modules.nixos.visualdocdir` and
`modules.homeManager.visualdocdir`.

Building PDF or HTML with DocDir needs Nix (on Windows via Docker or WSL);
editing does not.

## Build from source

```sh
git clone --recurse-submodules https://github.com/sandroro/VisualDocDir.git
cd VisualDocDir
```

With Nix, `direnv allow` (or `nix develop`) gives Rust and Node.js;
`nix build` builds all packages, also those for Windows. Otherwise install Rust (stable) and
Node.js 22.

```sh
cargo test --workspace && cargo clippy --workspace --all-targets
cargo run -q -p vdd-cli -- check doc                # checks the project's own documents
(cd editors/web && npm ci && npm test)              # builds the editor bundle, jsdom tests
(cd editors/vscode && npm ci && npm test)           # extension unit tests
cargo run --release -p vdd-app -- <folder>          # standalone app in Chromium/Edge
nix build .#VDDReq-html                             # the specification with DocDir
nix build                                           # extension and apps into result/ (Windows: nix.cmd, needs Docker)
```

To package the VS Code extension yourself (Linux and Windows), see
[Packaging the VS Code extension](CONTRIBUTING.md#packaging-the-vs-code-extension);
[CONTRIBUTING.md](CONTRIBUTING.md) also describes the rules for changes.

## Repository layout

| Path | Contents |
| --- | --- |
| `crates/vdd-core` | Rust core: lossless DocDir model, index, checks, structure operations as plans |
| `crates/vdd-lsp` | language server `vdd-lsp` for every editor |
| `crates/vdd-cli` | command line tool `vdd` |
| `crates/vdd-app` | standalone app (Tauri window or Chromium/Edge) |
| `editors/web` | visual editor (ProseMirror), source editor of the standalone app (CodeMirror) |
| `editors/vscode` | VS Code extension |
| `editors/vim` | Neovim and Vim/coc.nvim configurations |
| `doc/` | requirements, manual and schema docs – DocDir documents themselves |
| `templates/`, `schemas/` | document templates, fragment types, metadata schemas |
| `tools/` | Nix modules, offline image, release and test helpers |
| `docdir.toml`, `tools/docdir` | the documents of `doc/` as PDF and HTML: outputs and template |
| `external/DocDir` | DocDir as git submodule ([sandroro/DocDir](https://github.com/sandroro/DocDir), a fork with command line, Docker image and GitHub action) |

## Checks

These checks run for every pull request and for every state of `develop`
and `main`; the badges above show the last run on `main`.

| Check | What it verifies | Workflow |
| --- | --- | --- |
| Tests | Rust, web editor and extension on Linux and Windows, Neovim end to end, clippy without warnings | [CI](.github/workflows/ci.yml) |
| DocDir build | generated and edited documents still build with DocDir | [CI](.github/workflows/ci.yml) |
| No network access | the app opens no connections except to `127.0.0.1`; the isolation and firewall rules block | [CI](.github/workflows/ci.yml) |
| Licenses | [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) matches the bundled components | [CI](.github/workflows/ci.yml) |
| Documents | requirements and manual have no errors, PDF and HTML of all documents build | [CI](.github/workflows/ci.yml), [Documents](.github/workflows/docs.yml) |
| Workflows | syntax and security of the GitHub workflows (`actionlint`, `zizmor`) | [Security](.github/workflows/security.yml) |
| Credentials | no passwords, keys or tokens in the git history (`gitleaks`) | [Security](.github/workflows/security.yml) |
| Known vulnerabilities | Rust and npm dependencies against [OSV](https://osv.dev) (`osv-scanner`), also weekly | [Security](.github/workflows/security.yml) |

How the project protects its supply chain:

- **Pinned**: GitHub actions are fixed to a commit, dependencies by lock files.
- **Least privilege**: workflow tokens have no permissions except those a
  job names; only the job that publishes a release can write.
- **Releases without caches**, so that no other run can change what is
  published. `SHA256SUMS.txt` lists the checksums:
  `sha256sum --ignore-missing -c SHA256SUMS.txt`.
- **Updates are reviewed**: Dependabot proposes them at the earliest seven
  days after their release. DocDir updates come from
  [an own workflow](.github/workflows/docdir-update.yml), which checks origin
  and content of each release first. Nothing is merged automatically.
- **Accepted findings are public**, with the reason in
  [osv-scanner.toml](osv-scanner.toml).

The security checks run locally with `tools/security/check.sh` (needs Nix).
To report a vulnerability, see [SECURITY.md](SECURITY.md).

## Contributing, security, conduct

- [CONTRIBUTING.md](CONTRIBUTING.md) – how to report bugs, propose changes and submit pull requests
- [SECURITY.md](SECURITY.md) – how to report a vulnerability privately
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) – Contributor Covenant 2.1
- [CHANGELOG.md](CHANGELOG.md) – changes per version (German)

## License and disclaimer

Copyright © the VisualDocDir contributors.

VisualDocDir is free software: you can redistribute it and/or modify it
under the terms of the GNU General Public License as published by the Free
Software Foundation, either version 3 of the License, or (at your option)
any later version. See [LICENSE](LICENSE).

VisualDocDir is distributed in the hope that it will be useful, but
**WITHOUT ANY WARRANTY**; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. It edits files in
your working tree: keep your documents under version control and review
changes before you commit them.

DocDir is a separate project with its own license; VisualDocDir uses it as
an external tool and as a git submodule. Third-party components bundled in
the releases are listed with their licenses in
[THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). All product names
and trademarks belong to their respective owners.
