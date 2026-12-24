// Jira and DOORS imports (IMP-001 … IMP-006): connects DocDir's importers.
// gather-jira/gather-doors and import-jira/import-doors run through the build
// backend (Nix in Docker or native Nix), credentials from the VS Code secret
// store are passed only as temporary files, and the data is stored as DocDir
// does (data branch) or locally. For DOORS, DocDir's gather service usually
// provides the data branch; VisualDocDir then only fetches and shows it.
//
// dd:urn:uuid:0f257263-43ba-42d8-a174-da473c0c29f2?rel=implement
// dd:urn:uuid:b09c6827-8c26-42da-878e-03690fd3a2fe?rel=implement

import type { ChildProcess } from 'child_process';
import * as crypto from 'crypto';
import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import * as vscode from 'vscode';

import { AUTO, forImport } from './imagelib';
import * as proc from './proc';
import { containerFlake, curlrcFor, docdirUrl, flakeImports, gathersDoors, prepareDoorsDisplay, ImportSource, modulesCsv, needsSecret, netrcFor, parseProgress, Secrets, toolFlake, validateSource } from './importlib';

/** Import frame in a collection, as reported by the language server (`vdd/imports`). */
export interface ImportFrame {
  kind: string;
  alias: string;
  input: string;
  storage: 'branch' | 'local' | 'volume';
  /** DOORS: directory of the module in the data. */
  module?: string;
  dir: string;
  root: string | null;
  workdir: string | null;
}

/** Docker volume with imports of storage `volume` (IMP-005). */
export const IMPORT_VOLUME = 'vdd-import';

const SECRET = (name: string) => `visualdocdir.import.${name}`;
const KEY_PASS = (name: string) => `visualdocdir.import.${name}.keyPassphrase`;

export function sources(): ImportSource[] {
  return vscode.workspace.getConfiguration('visualdocdir.import').get<ImportSource[]>('sources', []);
}

export async function saveSource(src: ImportSource): Promise<void> {
  const config = vscode.workspace.getConfiguration('visualdocdir.import');
  const list = sources().filter((s) => s.name !== src.name);
  list.push(src);
  const target = vscode.workspace.workspaceFolders?.length ? vscode.ConfigurationTarget.Workspace : vscode.ConfigurationTarget.Global;
  await config.update('sources', list, target);
}

/** Asks for password/token (and pass phrase of the client key) and stores them in the secret store (IMP-003). */
export async function askSecrets(context: vscode.ExtensionContext, src: ImportSource): Promise<boolean> {
  if (needsSecret(src)) {
    const secret = await vscode.window.showInputBox({
      prompt:
        src.kind === 'doors'
          ? vscode.l10n.t('DOORS password of {0} at {1} (stored in the secret store of VS Code)', src.user ?? '', src.dataserver ?? '')
          : src.auth === 'token'
          ? vscode.l10n.t('Personal access token for {0} (stored in the secret store of VS Code)', src.url ?? '')
          : vscode.l10n.t('Password or API token of {0} at {1} (stored in the secret store of VS Code)', src.user ?? '', src.url ?? ''),
      password: true,
      ignoreFocusOut: true,
    });
    if (secret === undefined) return false;
    await context.secrets.store(SECRET(src.name), secret);
  }
  if (src.clientKey) {
    const pass = await vscode.window.showInputBox({
      prompt: vscode.l10n.t('Pass phrase of the client key {0} (empty if none)', src.clientKey),
      password: true,
      ignoreFocusOut: true,
    });
    if (pass === undefined) return false;
    if (pass) await context.secrets.store(KEY_PASS(src.name), pass);
    else await context.secrets.delete(KEY_PASS(src.name));
  }
  return true;
}

async function secretsOf(context: vscode.ExtensionContext, src: ImportSource): Promise<Secrets | null> {
  let secret = await context.secrets.get(SECRET(src.name));
  if (needsSecret(src) && !secret) {
    if (!(await askSecrets(context, src))) return null;
    secret = await context.secrets.get(SECRET(src.name));
  }
  return { secret, keyPassphrase: await context.secrets.get(KEY_PASS(src.name)) };
}

export async function forgetSecrets(context: vscode.ExtensionContext, name: string): Promise<void> {
  await context.secrets.delete(SECRET(name));
  await context.secrets.delete(KEY_PASS(name));
}

function available(cmd: 'nix' | 'docker'): Promise<boolean> {
  const args = cmd === 'docker' ? ['info', '--format', '{{.ServerVersion}}'] : ['--version'];
  return new Promise((resolve) => proc.execFile(cmd, args, { timeout: 20000 }, (err) => resolve(!err)));
}

function exec(cmd: string, args: string[], opts: { cwd?: string; env?: NodeJS.ProcessEnv } = {}, net: proc.Net = 'local'): Promise<string> {
  return new Promise((resolve, reject) =>
    proc.execFile(
      cmd,
      args,
      { ...opts, maxBuffer: 64 * 1024 * 1024 },
      (err, stdout, stderr) => (err ? reject(new Error(`${cmd} ${args[0]}: ${stderr || proc.describe(err)}`)) : resolve(stdout.trim())),
      net,
    ),
  );
}

/** Private temporary directory (removed by the caller). */
function privateDir(prefix: string): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), prefix));
  fs.chmodSync(dir, 0o700);
  return dir;
}

function writePrivate(file: string, text: string): void {
  fs.writeFileSync(file, text, { mode: 0o600 });
}

/** Messages for typical failures of gather-jira, from its log. */
function explain(log: string): string | null {
  if (/returned error: 401|status 401|You are not authenticated/i.test(log)) return vscode.l10n.t('Authentication failed (HTTP 401): check user and password/token (command "Set import credentials").');
  if (/returned error: 403/i.test(log)) return vscode.l10n.t('Access denied (HTTP 403): the user may not read the issues or must solve a CAPTCHA in the browser first.');
  if (/returned error: 400/i.test(log)) return vscode.l10n.t('Jira rejected the query (HTTP 400): check the JQL.');
  if (/returned error: 404/i.test(log)) return vscode.l10n.t('Not found (HTTP 404): check the server URL (without /rest/api/2).');
  if (/SSL certificate problem|unable to get local issuer|self.signed/i.test(log)) return vscode.l10n.t('The server certificate is not trusted: configure the CA certificates (caFile).');
  if (/Could not resolve host|Failed to connect|Connection refused|timed out/i.test(log)) return vscode.l10n.t('The server cannot be reached from the build backend: check URL and proxy.');
  if (/VDD: no issues/.test(log)) return vscode.l10n.t('The query returned no issues.');
  if (/VDD: module directory/.test(log)) return vscode.l10n.t('The module directory of the import is not in the DOORS data; check "module" in imports/<name>/import.json.');
  if (/win-doors-installer|wine-doors|requireFile|DOORS.*installer/i.test(log)) return vscode.l10n.t('The DOORS client is not in the Nix store (DocDir\'s wine-doors needs the DOORS installer). Use DocDir\'s gather service instead (no dataserver).');
  if (/xhost|cannot open display/i.test(log)) return vscode.l10n.t('gather-doors found no X server (xvfb-run).');
  return null;
}

export interface ImportResult {
  status: 'ok' | 'failed' | 'cancelled' | 'not-started';
  /** Imported issues (Jira) or DOORS objects. */
  count?: number;
  message?: string;
}

/** Number of fragments (directories with name.txt) below `dir`. */
function countFragments(dir: string): number {
  let n = 0;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    if (!e.isDirectory() || e.name.startsWith('@')) continue;
    const p = path.join(dir, e.name);
    if (fs.existsSync(path.join(p, 'name.txt'))) n++;
    n += countFragments(p);
  }
  return n;
}

/**
 * Runs an import: DocDir's gather tool (gather-jira, gather-doors) writes the
 * data into `.vdd/import/<alias>/data` – for DOORS usually DocDir's gather
 * service has pushed it to `data/doors-<alias>` already and it is fetched –
 * DocDir's converter (import-jira, import-doors) creates the WorkingDir for
 * display (`…/workdir`), and the data is stored according to the frame.
 */
export async function runImport(context: vscode.ExtensionContext, src: ImportSource, frame: ImportFrame, log: vscode.OutputChannel): Promise<ImportResult> {
  const problems = validateSource(src);
  if (problems.length) return { status: 'not-started', message: vscode.l10n.t('Import source {0} is incomplete: {1}', src.name, problems.join('; ')) };
  if (!frame.root) return { status: 'not-started', message: vscode.l10n.t('No flake.nix found above {0}.', frame.dir) };
  const root = frame.root;
  const jira = src.kind === 'jira';
  // DOORS: DocDir's gather service provides the data branch; VisualDocDir only connects it.
  const doorsService = src.kind === 'doors' && !gathersDoors(src);
  const config = vscode.workspace.getConfiguration('visualdocdir.build');
  let backend = config.get<string>('backend', 'auto');
  if (backend === 'auto') backend = (await available('nix')) ? 'nix' : (await available('docker')) ? 'docker' : '';
  if (!backend || (backend === 'docker' && !(await available('docker')))) {
    return { status: 'not-started', message: vscode.l10n.t('Neither Nix nor a running Docker was found. Start Docker (e.g. Docker Desktop or Rancher Desktop), install Nix, or set visualdocdir.build.backend.') };
  }
  const secrets = await secretsOf(context, src);
  if (!secrets) return { status: 'not-started' };

  const base = path.join(root, '.vdd', 'import', frame.alias);
  const next = path.join(root, '.vdd', 'import', `${frame.alias}.new`);
  fs.rmSync(next, { recursive: true, force: true });
  fs.mkdirSync(path.join(next, 'data'), { recursive: true });
  fs.mkdirSync(path.join(next, 'workdir'), { recursive: true });
  const started = Date.now();
  log.clear();
  log.show(true);
  const what = jira ? `Jira import ${src.name}: ${src.url} – ${src.jql}` : `DOORS import ${src.name}: ${doorsService ? `data/${frame.input} (DocDir gather service)` : src.dataserver}`;
  log.appendLine(`[VisualDocDir ${new Date().toLocaleTimeString()}] ${what} (${backend})`);
  // ENV-006: the one exception of the offline mode, stated in the log.
  if (proc.offline()) log.appendLine(vscode.l10n.t('[VisualDocDir] offline mode: only this DocDir import runs with network'));

  if (doorsService) {
    // The data branch of DocDir's gather service; a local branch is used as it is.
    const remote = src.remote || 'origin';
    const ref = `refs/heads/data/${frame.input}`;
    try {
      await exec('git', ['fetch', remote, `+${ref}:${ref}`], { cwd: root }, 'import');
      log.appendLine(`[VisualDocDir] fetched ${remote} data/${frame.input}`);
    } catch (e) {
      log.appendLine(`[VisualDocDir] fetch of data/${frame.input} from ${remote} failed: ${(e as Error).message}`);
    }
    if (!(await extractBranch(root, frame.input, path.join(next, 'data')).catch(() => false))) {
      fs.rmSync(next, { recursive: true, force: true });
      return { status: 'failed', message: vscode.l10n.t('Branch data/{0} not found. It is written by DocDir\'s gather-doors service (or configure dataserver to run gather-doors here).', frame.input) };
    }
  }

  // Credentials and tool flake: private temporary directory, always removed (IMP-003).
  const tmp = privateDir('vdd-import-');
  const flakeText = fs.readFileSync(path.join(root, 'flake.nix'), 'utf8');
  fs.mkdirSync(path.join(tmp, 'flake'));
  fs.writeFileSync(path.join(tmp, 'flake', 'flake.nix'), toolFlake(docdirUrl(flakeText) ?? 'github:sandroro/DocDir'));
  if (fs.existsSync(path.join(root, 'flake.lock'))) fs.copyFileSync(path.join(root, 'flake.lock'), path.join(tmp, 'flake', 'flake.lock'));
  const secretDir = path.join(tmp, 'secrets');
  fs.mkdirSync(secretDir, { mode: 0o700 });
  fs.writeFileSync(path.join(secretDir, 'collection-flake.nix'), containerFlake(flakeText));
  const docker = backend === 'docker';
  const fileMap = new Map<string, string>();
  const mapFile = (f: string) => {
    const abs = path.isAbsolute(f) ? f : path.join(root, f);
    if (!docker) return abs;
    if (!fileMap.has(abs)) {
      const name = `f${fileMap.size}-${path.basename(abs)}`;
      fs.copyFileSync(abs, path.join(secretDir, name));
      fileMap.set(abs, `/secrets/${name}`);
    }
    return fileMap.get(abs)!;
  };

  let text = '';
  try {
    const secretPath = docker ? '/secrets' : secretDir;
    const env: Record<string, string> = { VDD_SECRETS: secretPath };
    const F = "--extra-experimental-features 'nix-command flakes'";
    const shell = (pkgs: string) => `nix ${F} shell --inputs-from "path:$VDD_FLAKE" ${pkgs} -c`;
    // Paths, query and servers come as environment variables (no quoting issues).
    const lines = ['set -eu'];
    if (jira) {
      const netrc = netrcFor(src, secrets);
      if (netrc) writePrivate(path.join(secretDir, 'netrc'), netrc);
      writePrivate(path.join(secretDir, '.curlrc'), curlrcFor(src, secrets, mapFile));
      Object.assign(env, { JIRA_URL: src.url!.replace(/\/+$/, ''), JIRA_JQL: src.jql!, CURL_HOME: secretPath });
      if (netrc) env.NETRC = `${secretPath}/netrc`;
      lines.push(
        'cd "$VDD_OUT/data"',
        `${shell('docdir#docdir.gather-jira')} gather-jira -s "$JIRA_URL" "$JIRA_JQL"`,
        'set -- "$VDD_OUT"/data/*.json',
        `[ -e "$1" ] || { echo 'VDD: no issues'; exit 3; }`,
        'echo "VDD: converting $# issues"',
        'cd "$VDD_OUT/workdir"',
        `${shell('docdir#docdir.import-jira')} docdir-import-jira "$JIRA_JQL" "$JIRA_URL" "$@"`,
      );
    } else {
      if (!doorsService) {
        // gather-doors as DocDir's service runs it: user, password file, modules, servers.
        writePrivate(path.join(secretDir, 'password'), secrets.secret ?? '');
        fs.writeFileSync(path.join(secretDir, 'mods.csv'), modulesCsv(src.modules ?? []));
        Object.assign(env, { DOORS_USER: src.user ?? '', DOORS_DATASERVER: src.dataserver ?? '', DOORS_LICENSE: src.licenseserver ?? '' });
        lines.push(
          'cd "$VDD_OUT/data"',
          'echo "VDD: gathering DOORS modules"',
          `${shell('docdir#docdir.gather-doors nixpkgs#xvfb-run')} xvfb-run -d gather-doors "$DOORS_USER" "$VDD_SECRETS/password" "$VDD_SECRETS/mods.csv" "$DOORS_DATASERVER" "$DOORS_LICENSE"`,
        );
      }
      // Conversion as in the build: the collection's `doc.<alias>.workdir`
      // (DocDir's import-doors only runs inside its own derivation).
      // Other imports of the collection get an empty directory (flake inputs must resolve).
      const others = flakeImports(flakeText).filter((i) => i.input !== frame.input);
      Object.assign(env, {
        DOORS_MODULE: frame.module ?? '',
        VDD_ALIAS: frame.alias,
        VDD_INPUT: frame.input,
        VDD_OTHERS: others.map((i) => `--override-input ${i.input} path:/tmp/vdd-empty`).join(' '),
      });
      lines.push(
        'M="$VDD_OUT/data/$DOORS_MODULE"',
        `[ -d "$M" ] || { echo "VDD: module directory '$DOORS_MODULE' not in the data"; exit 3; }`,
        'echo "VDD: converting"',
        'mkdir -p /tmp/vdd-empty',
        'C="$VDD_COLL"',
        // Docker: copy without .git/.vdd (Windows bind mounts are slow and the data comes from /out).
        `if [ -n "\${VDD_COPY:-}" ]; then mkdir -p /tmp/vdd-coll && tar -C "$VDD_COLL" --exclude=./.git --exclude=./.vdd --exclude='./result*' -cf - . | tar -C /tmp/vdd-coll -xf - && C=/tmp/vdd-coll && cp "$VDD_SECRETS/collection-flake.nix" "$C/flake.nix"; fi`,
        'E=$(mktemp -d)',
        `nix ${F} --option sandbox false build "path:$C#legacyPackages.x86_64-linux.doc.$VDD_ALIAS.workdir" --override-input "$VDD_INPUT" "path:$VDD_OUT/data" $VDD_OTHERS -L -o "$E/wd"`,
        'cp -rL "$E/wd/." "$VDD_OUT/workdir/"',
        'chmod -R u+w "$VDD_OUT/workdir"',
        'rm -rf "$VDD_OUT/workdir/nix-support"',
      );
    }
    const script = lines.join('\n');
    if (docker) Object.assign(env, { VDD_OUT: '/out', VDD_FLAKE: '/flake', VDD_COLL: '/coll', VDD_COPY: '1' });
    else Object.assign(env, { VDD_OUT: next, VDD_FLAKE: path.join(tmp, 'flake'), VDD_COLL: root });

    const title = jira ? vscode.l10n.t('Jira import: {0}', src.name) : vscode.l10n.t('DOORS import: {0}', src.name);
    const result = await vscode.window.withProgress(
      { location: vscode.ProgressLocation.Notification, title, cancellable: true },
      async (progress, token): Promise<number> => {
        progress.report({ message: jira ? vscode.l10n.t('connecting to {0}…', src.url ?? '') : vscode.l10n.t('starting…') });
        let child: ChildProcess | undefined;
        const container = `vdd-import-${process.pid}-${Date.now()}`;
        token.onCancellationRequested(() => {
          if (docker) proc.execFile('docker', ['kill', container], {}, () => {});
          child?.kill();
        });
        return new Promise<number>((resolve) => {
          if (docker) {
            const image = forImport(config.get<string>('dockerImage', AUTO));
            const volume = config.get<string>('nixStoreVolume', 'vdd-nix');
            const args = ['run', '--rm', '--name', container, ...(volume ? ['-v', `${volume}:/nix`] : [])];
            args.push('-v', `${path.join(tmp, 'flake')}:/flake:ro`, '-v', `${secretDir}:/secrets:ro`, '-v', `${next}:/out`);
            if (!jira) args.push('-v', `${root}:/coll:ro`);
            for (const [k, v] of Object.entries(env)) args.push('-e', `${k}=${v}`);
            for (const k of ['HTTP_PROXY', 'HTTPS_PROXY', 'NO_PROXY', 'http_proxy', 'https_proxy', 'no_proxy']) if (process.env[k]) args.push('-e', `${k}=${process.env[k]}`);
            args.push(image, 'sh', '-c', script);
            child = proc.spawn('docker', args, {}, 'import');
          } else {
            child = proc.spawn('sh', ['-c', script], { env: { ...process.env, ...env } }, 'import');
          }
          const onData = (d: Buffer) => {
            const s = d.toString();
            text += s;
            // Secrets never reach the log: the tools print no credentials, but be safe.
            log.append(secrets.secret ? s.split(secrets.secret).join('***') : s);
            for (const line of s.split('\n')) {
              const p = parseProgress(line);
              // The first request knows no total yet (gather-jira starts with maxResults + 1).
              if (p && p.start === 0 && p.total === p.page + 1) progress.report({ message: vscode.l10n.t('first page…') });
              else if (p) progress.report({ message: vscode.l10n.t('issues {0}–{1} of {2}', p.start + 1, Math.min(p.start + p.page, p.total), p.total) });
              if (line.startsWith('VDD: gathering')) progress.report({ message: vscode.l10n.t('gathering DOORS modules (DOORS client)…') });
              if (line.startsWith('VDD: converting')) progress.report({ message: vscode.l10n.t('converting into a DocDir WorkingDir…') });
            }
          };
          child.stdout?.on('data', onData);
          child.stderr?.on('data', onData);
          child.on('error', (e) => {
            log.appendLine(String(e));
            resolve(-1);
          });
          child.on('close', (c) => resolve(token.isCancellationRequested ? -2 : (c ?? -1)));
        });
      },
    );
    if (result === -2) {
      fs.rmSync(next, { recursive: true, force: true });
      return { status: 'cancelled' };
    }
    if (result !== 0) {
      fs.rmSync(next, { recursive: true, force: true });
      return { status: 'failed', message: explain(text) ?? undefined };
    }
  } catch (e) {
    fs.rmSync(next, { recursive: true, force: true });
    return { status: 'failed', message: e instanceof Error ? e.message : String(e) };
  } finally {
    // Never leave credentials behind (IMP-003).
    fs.rmSync(tmp, { recursive: true, force: true });
  }

  let count: number;
  if (jira) {
    // What was gathered, as DocDir's gather service records it (mergeIssues reads it).
    fs.writeFileSync(path.join(next, 'data', 'inputs.json'), JSON.stringify({ url: src.url!.replace(/\/+$/, ''), jql: src.jql }) + '\n');
    count = fs.readdirSync(path.join(next, 'data')).filter((f) => f.endsWith('.json') && f !== 'inputs.json').length;
  } else {
    count = countFragments(path.join(next, 'workdir'));
    prepareDoorsDisplay(path.join(next, 'workdir'), frame.alias);
  }
  fs.rmSync(base, { recursive: true, force: true });
  fs.renameSync(next, base);

  const data = path.join(base, 'data');
  let stored = '';
  if (doorsService && frame.storage === 'branch') stored = vscode.l10n.t('branch {0} (DocDir gather service)', `data/${frame.input}`);
  else if (frame.storage === 'branch') stored = await commitData(root, frame.input, data, `update ${frame.input} ${jira ? src.jql : 'DOORS export'}`);
  else if (frame.storage === 'volume') {
    await copyToVolume(frame.alias, data);
    fs.rmSync(data, { recursive: true, force: true });
    stored = vscode.l10n.t('Docker volume {0}', `${IMPORT_VOLUME}:/${frame.alias}`);
  } else stored = path.relative(root, data);
  const seconds = Math.round((Date.now() - started) / 1000);
  log.appendLine(`[VisualDocDir] ${count} ${jira ? 'issues' : 'DOORS objects'} in ${seconds} s; data: ${stored}`);
  return { status: 'ok', count, message: stored };
}

/**
 * Commits `dataDir` as the next commit of branch `data/<input>` (orphan
 * history of the data, DocDir workflow) without touching the working tree
 * or the index. Returns a description; pushing is up to the user.
 */
export async function commitData(root: string, input: string, dataDir: string, message: string): Promise<string> {
  const gitDir = await exec('git', ['rev-parse', '--absolute-git-dir'], { cwd: root });
  const branch = `data/${input}`;
  const index = path.join(os.tmpdir(), `vdd-import-index-${crypto.randomBytes(6).toString('hex')}`);
  const env = { ...process.env, GIT_INDEX_FILE: index };
  try {
    const git = (args: string[]) => exec('git', ['--git-dir', gitDir, '--work-tree', dataDir, ...args], { cwd: dataDir, env });
    // The data is stored as it is (JSON with LF), independent of core.autocrlf.
    await git(['-c', 'core.autocrlf=false', 'add', '-A', '.']);
    const tree = await git(['write-tree']);
    const parent = await exec('git', ['--git-dir', gitDir, 'rev-parse', '--verify', '-q', `refs/heads/${branch}`]).catch(() => '');
    if (parent && (await exec('git', ['--git-dir', gitDir, 'rev-parse', `${parent}^{tree}`])) === tree) return vscode.l10n.t('branch {0} (unchanged)', branch);
    const commit = await exec('git', ['--git-dir', gitDir, 'commit-tree', tree, '-m', message, ...(parent ? ['-p', parent] : [])], { env: process.env });
    await exec('git', ['--git-dir', gitDir, 'update-ref', `refs/heads/${branch}`, commit, ...(parent ? [parent] : [])]);
    return vscode.l10n.t('branch {0} ({1})', branch, commit.slice(0, 8));
  } finally {
    fs.rmSync(index, { force: true });
  }
}

/** Copies the data into the Docker volume of imports (`/<alias>`). */
async function copyToVolume(alias: string, dataDir: string): Promise<void> {
  const image = forImport(vscode.workspace.getConfiguration('visualdocdir.build').get<string>('dockerImage', AUTO));
  await exec('docker', ['run', '--rm', '-v', `${IMPORT_VOLUME}:/import`, '-v', `${dataDir}:/d:ro`, image, 'sh', '-c', `rm -rf '/import/${alias}' && mkdir -p '/import/${alias}' && cp -r /d/. '/import/${alias}/'`]);
}

/** Extracts branch `data/<input>` into `dir` (fresh clones without local data). */
export async function extractBranch(root: string, input: string, dir: string): Promise<boolean> {
  const ref = `refs/heads/data/${input}`;
  const ok = await exec('git', ['rev-parse', '--verify', '-q', ref], { cwd: root }).then(
    () => true,
    () => false,
  );
  if (!ok) return false;
  fs.mkdirSync(dir, { recursive: true });
  const files = (await exec('git', ['ls-tree', '-r', '--name-only', ref], { cwd: root })).split('\n').filter(Boolean);
  for (const f of files) {
    const content = await new Promise<Buffer>((resolve, reject) =>
      proc.execFileBuffer('git', ['cat-file', 'blob', `${ref}:${f}`], { cwd: root, maxBuffer: 256 * 1024 * 1024 }, (err, out) => (err ? reject(err) : resolve(out))),
    );
    fs.mkdirSync(path.dirname(path.join(dir, f)), { recursive: true });
    fs.writeFileSync(path.join(dir, f), content);
  }
  return true;
}
