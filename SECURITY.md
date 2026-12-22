# Security policy

VisualDocDir is built for confidential documents in air-gapped networks.
Reports about anything that could leak data, reach the network unexpectedly
or execute untrusted content are especially welcome.

## Supported versions

Security fixes go into the latest release. Versions with an odd minor
number (`26.1.x`) are pre-releases (beta); during the beta phase only the
newest one is supported.

## Reporting a vulnerability

Please **do not open a public issue**. Report privately through GitHub:

1. Open the repository's **Security** tab.
2. Choose **Report a vulnerability** (private vulnerability reporting).
3. Describe the problem, the affected version and component (VS Code
   extension, standalone app, language server, CLI, Nix package) and how to
   reproduce it. Do not include confidential documents; a reduced example
   is enough.

You will get an acknowledgement as soon as possible, usually within a
week. We will keep you informed, agree on a disclosure date with you and
credit you in the release notes unless you prefer otherwise.

## Automated checks

Every change is checked for insecure workflows, credentials and known
vulnerabilities of the dependencies, see [Checks](README.md#checks).

## Scope

In scope, for example:

- network connections that the offline mode (ENV-006) or the network
  isolation (ENV-007/ENV-008) should prevent,
- secrets (Jira/DOORS credentials) ending up in settings, logs or files,
- the local HTTP server of the standalone app accepting requests from
  other origins or serving files outside the workspace,
- document content (Markdown, imported data) executing script in the editor.

Out of scope: vulnerabilities in DocDir, Nix, VS Code or other third-party
software – please report them to those projects (we are glad to help
coordinate if VisualDocDir is affected).
