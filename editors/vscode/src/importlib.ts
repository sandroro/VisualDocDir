// Helpers of the imports without VS Code dependencies (unit-tested):
// credentials files for DocDir's gather-jira and gather-doors (IMP-002,
// IMP-003), progress of the log (IMP-001) and the import inputs of a
// collection flake (IMP-005).

import * as fs from 'fs';
import * as path from 'path';

/** A configured import source (`visualdocdir.import.sources`). */
export interface ImportSource {
  /** Alias of the import document; also names secret and data. */
  name: string;
  kind: 'jira' | 'doors';
  /** Jira: base URL of the server, e.g. https://jira.example.org (self-hosted too). */
  url?: string;
  /** Jira: query. */
  jql?: string;
  /** `password`: user + password or API token (HTTP Basic); `token`: personal access token (Bearer); `none`. */
  auth: 'password' | 'token' | 'none';
  user?: string;
  /** PEM file(s) with own CA certificates. */
  caFile?: string;
  /** Client certificate (PEM) and its key. */
  clientCert?: string;
  clientKey?: string;
  /** e.g. http://proxy.example:3128 */
  proxy?: string;
  /** Hosts without proxy, comma separated. */
  noProxy?: string;
  /**
   * DOORS: without `dataserver` the data comes from DocDir's gather service
   * (branch `data/doors-<name>` of this remote, default origin). With it,
   * VisualDocDir runs gather-doors itself (needs DocDir's DOORS client).
   */
  remote?: string;
  /** DOORS data server, e.g. 36677@doors.example. */
  dataserver?: string;
  /** DOORS license server (TELELOGIC_LICENSE_FILE). */
  licenseserver?: string;
  /** DOORS modules: `<module id>,/<project>,<module name>`. */
  modules?: string[];
}

export interface Secrets {
  /** Password, API token or personal access token. */
  secret?: string;
  /** Pass phrase of the client key. */
  keyPassphrase?: string;
}

/** gather-doors runs DOORS itself (instead of using DocDir's gather service). */
export function gathersDoors(src: ImportSource): boolean {
  return src.kind === 'doors' && !!src.dataserver;
}

/** Whether the source needs a password or token from the secret store. */
export function needsSecret(src: ImportSource): boolean {
  return src.kind === 'jira' ? src.auth !== 'none' : gathersDoors(src);
}

/** Module list of gather-doors (`mods.csv`). */
export function modulesCsv(modules: string[]): string {
  for (const m of modules) {
    if (!/^[0-9a-fA-F]+,\/[^,\r\n]+,[^,\r\n]+$/.test(m.trim())) throw new Error(`DOORS module '${m}': expected <module id>,/<project>,<module name>`);
  }
  return modules.map((m) => m.trim()).join('\n') + '\n';
}

/** Host name of a URL for netrc (`machine`). */
export function hostOf(url: string): string {
  return new URL(url).hostname;
}

/** A netrc/curlrc value in double quotes (supported by curl since 7.84). */
function quoted(v: string): string {
  return `"${v.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`;
}

/** Rejects control characters that would end a line in the files. */
function checkValue(name: string, v: string): string {
  if (/[\r\n\0]/.test(v)) throw new Error(`${name} contains a line break`);
  return v;
}

/** netrc for HTTP Basic (user + password or API token), or null. */
export function netrcFor(src: ImportSource, secrets: Secrets): string | null {
  if (src.kind !== 'jira' || src.auth !== 'password' || !src.url) return null;
  if (!src.user || !secrets.secret) throw new Error('user and password (or API token) are required');
  return `machine ${hostOf(src.url)}\nlogin ${quoted(checkValue('user', src.user))}\npassword ${quoted(checkValue('password', secrets.secret))}\n`;
}

/**
 * curl configuration (`.curlrc`, read by the curl that gather-jira calls):
 * bearer token, CA certificates, client certificate and proxy. `files` maps
 * the configured file to the path seen by curl (e.g. inside the container).
 */
export function curlrcFor(src: ImportSource, secrets: Secrets, files: (f: string) => string): string {
  const lines = ['# VisualDocDir import – temporary, deleted after the import', 'fail-with-body', 'show-error'];
  if (src.auth === 'token') {
    if (!secrets.secret) throw new Error('the personal access token is missing');
    lines.push(`header = ${quoted(`Authorization: Bearer ${checkValue('token', secrets.secret)}`)}`);
  }
  if (src.caFile) lines.push(`cacert = ${quoted(files(src.caFile))}`);
  if (src.clientCert) lines.push(`cert = ${quoted(files(src.clientCert))}`);
  if (src.clientKey) lines.push(`key = ${quoted(files(src.clientKey))}`);
  if (secrets.keyPassphrase) lines.push(`pass = ${quoted(checkValue('pass phrase', secrets.keyPassphrase))}`);
  if (src.proxy) lines.push(`proxy = ${quoted(checkValue('proxy', src.proxy))}`);
  if (src.noProxy) lines.push(`noproxy = ${quoted(checkValue('noProxy', src.noProxy))}`);
  return lines.join('\n') + '\n';
}

/** Problems of a source configuration; empty if usable. */
export function validateSource(src: Partial<ImportSource>): string[] {
  const out: string[] = [];
  if (!src.name || !/^[A-Za-z0-9][\w-]*$/.test(src.name)) out.push('name: letters, digits, - and _');
  if (src.kind === 'doors') {
    if (src.dataserver) {
      if (!src.licenseserver) out.push('licenseserver: required with dataserver');
      if (!src.user) out.push('user: required with dataserver');
      if (!src.modules?.length) out.push('modules: required with dataserver');
      else {
        try {
          modulesCsv(src.modules);
        } catch (e) {
          out.push(`modules: ${(e as Error).message}`);
        }
      }
    }
    return out;
  }
  if (src.kind !== 'jira') out.push('kind: jira or doors');
  try {
    const u = new URL(src.url ?? '');
    if (!/^https?:$/.test(u.protocol)) out.push('url: http(s) only');
  } catch {
    out.push('url: not a valid URL');
  }
  if (!src.jql?.trim()) out.push('jql: empty');
  if (!['password', 'token', 'none'].includes(src.auth ?? '')) out.push('auth: password, token or none');
  if (src.auth === 'password' && !src.user) out.push('user: required for auth password');
  return out;
}

/** Progress line of gather-jira: `Gather JIRA (<url>): page <start>/<total> (<max>)`. */
export function parseProgress(line: string): { start: number; total: number; page: number } | null {
  const m = /Gather JIRA \(.*\): page (\d+)\/(\d+) \((\d+)\)/.exec(line);
  if (!m) return null;
  return { start: Number(m[1]), total: Number(m[2]), page: Number(m[3]) };
}

/** An import input of a collection flake (`… # vdd:import <storage>`). */
export interface FlakeImport {
  input: string;
  kind: string;
  alias: string;
  url: string;
  storage: 'branch' | 'local' | 'volume';
}

/** Import inputs declared in a collection `flake.nix`. */
export function flakeImports(flake: string): FlakeImport[] {
  const out: FlakeImport[] = [];
  const re = /^\s*(([a-z]+)-([\w-]+)) = \{ url = "([^"]*)"; flake = false; \}; # vdd:import (branch|local|volume)\s*$/gm;
  for (let m = re.exec(flake); m; m = re.exec(flake)) {
    out.push({ input: m[1], kind: m[2], alias: m[3], url: m[4], storage: m[5] as FlakeImport['storage'] });
  }
  return out;
}

/**
 * `flake.nix` for a build in a container: data branches of a collection
 * without remote are referenced as `git+file://<host path>` (on Windows
 * `C:/…`), which Nix in the Linux container cannot even parse – although
 * every import input is overridden. Such inputs get the local data path
 * instead (it is overridden as well); everything else stays as it is.
 */
export function containerFlake(flake: string): string {
  const imports = flakeImports(flake).filter((i) => i.url.startsWith('git+file:'));
  return flake
    .split('\n')
    .map((line) => {
      const i = imports.find((x) => line.trimStart().startsWith(`${x.input} = { url = "${x.url}";`));
      return i ? line.replace(`url = "${i.url}"`, `url = "path:./.vdd/import/${i.alias}/data"`) : line;
    })
    .join('\n');
}

/**
 * Flake attribute name of a document: imported content lives in
 * `.vdd/import/<name>/workdir/…` and is built as the import `<name>`, not
 * under the alias of its display copy (IMP-004).
 */
export function buildAlias(docDir: string, alias: string): string {
  const parts = docDir.split(/[\\/]+/);
  for (let i = 0; i + 3 < parts.length; i++) {
    if (parts[i] === '.vdd' && parts[i + 1] === 'import' && parts[i + 3] === 'workdir') return parts[i + 2];
  }
  return alias;
}

/** The `docdir.url` of a flake (for a minimal flake with the same lock). */
export function docdirUrl(flake: string): string | null {
  return /docdir\.url\s*=\s*"([^"]+)"/.exec(flake)?.[1] ?? null;
}

/** Minimal flake with DocDir and nixpkgs; used with the collection's flake.lock to run DocDir tools. */
export function toolFlake(docdir: string): string {
  return `{\n  inputs = {\n    docdir.url = "${docdir}";\n    nixpkgs.follows = "docdir/nixpkgs";\n  };\n  outputs = _: { };\n}\n`;
}

/**
 * Display copy of an import-doors WorkingDir (never built): the module gets
 * the import name as alias, and the meta parts `meta.json.<n>` – merged by
 * DocDir's redo rule when building – are merged into `meta.json` so that
 * short name and dates show in the editor.
 */
export function prepareDoorsDisplay(workdir: string, alias: string): void {
  if (!fs.existsSync(path.join(workdir, 'alias.txt'))) fs.writeFileSync(path.join(workdir, 'alias.txt'), alias);
  const walk = (dir: string) => {
    const parts = fs
      .readdirSync(dir)
      .filter((f) => /^meta\.json\.\d+$/.test(f))
      .sort((a, b) => Number(a.split('.').pop()) - Number(b.split('.').pop()));
    if (parts.length && !fs.existsSync(path.join(dir, 'meta.json'))) {
      const meta: Record<string, unknown> = {};
      for (const p of parts) {
        try {
          Object.assign(meta, JSON.parse(fs.readFileSync(path.join(dir, p), 'utf8')));
        } catch {
          // not JSON: left to DocDir's build
        }
      }
      fs.writeFileSync(path.join(dir, 'meta.json'), JSON.stringify(meta));
      for (const p of parts) fs.rmSync(path.join(dir, p));
      for (const f of ['redo.target', 'default.json.do']) fs.rmSync(path.join(dir, f), { force: true });
    }
    for (const e of fs.readdirSync(dir, { withFileTypes: true })) if (e.isDirectory() && !e.name.startsWith('@')) walk(path.join(dir, e.name));
  };
  walk(workdir);
}
