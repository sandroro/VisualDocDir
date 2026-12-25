# Code signing policy

**Status: being prepared.** VisualDocDir applies for free code signing by the
SignPath Foundation. Until it is accepted and set up, the Windows programs of
a release are unsigned; `SHA256SUMS.txt` lets you check every download.

Once it is active: Free code signing provided by
[SignPath.io](https://about.signpath.io/), certificate by
[SignPath Foundation](https://signpath.org/).

## What is signed

Only our own programs, built from this repository: `VisualDocDir.exe`
(standalone app) and `vdd-lsp.exe` (language server), wherever a release
contains them. Third-party files such as `WebView2Loader.dll` are never
signed by us.

The programs are built by [`release.yml`](.github/workflows/release.yml) with
Nix on runners of GitHub, never on a personal machine. SignPath gets only
these two programs and accepts them only with the product name and version
given in [the artifact configuration](.signpath/artifact-configurations/windows-programs.xml).
The workflow puts the signed programs into the packages only if nothing but
the signature differs from what it built. The private key stays with SignPath.

## Roles

| Role | Who |
| --- | --- |
| Authors | everyone who opens a pull request |
| Committers and reviewers | [@sandroro](https://github.com/sandroro) |
| Approvers | [@sandroro](https://github.com/sandroro) |

Changes reach `develop` and `main` only through pull requests. Every signature
of a release is approved by hand in SignPath. Reviewers and approvers use
multi-factor authentication for GitHub and SignPath.

## Privacy

This program will not transfer any information to other networked systems
unless specifically requested by the user or the person installing or operating
it. There is no telemetry. Connections are made only for actions the user
starts, for example a build with Docker or Nix, or an import from Jira or
DOORS; the offline mode blocks them.

## Setup (maintainer)

1. Apply at [signpath.org](https://signpath.org/) with this repository and
   this page. Turn on multi-factor authentication for GitHub before.
2. In SignPath, after the acceptance:
   - project with the slug `VisualDocDir`, linked to this repository with the
     trusted build system *GitHub.com*,
   - artifact configuration with the slug `windows-programs` and the content of
     [`windows-programs.xml`](.signpath/artifact-configurations/windows-programs.xml),
   - signing policies `test-signing` (test certificate) and `release-signing`
     (certificate of the foundation, approval by hand),
   - an API token of a user who may submit to both policies.
3. In this repository, *Settings → Secrets and variables → Actions*:
   - secret `SIGNPATH_API_TOKEN`,
   - variable `SIGNPATH_ORGANIZATION_ID` – this one switches SignPath on,
   - variable `SIGNPATH_PROJECT_SLUG` only if the slug is another one.
4. Start the workflow *Release* by hand without "publish": the dry run signs
   with `test-signing`. Windows does not trust that certificate.
5. A release waits up to five hours for your approval in SignPath. If it was
   too late, run the failed jobs again; that sends a new request.

## Report a problem

Report a signed file that should not exist or misbehaves as described in
[SECURITY.md](SECURITY.md).
