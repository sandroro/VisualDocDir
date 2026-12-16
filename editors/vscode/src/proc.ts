// The only place where the extension starts external programs and opens
// URLs (ENV-005): Git, Nix, Docker and the import scripts. In the offline mode
// (`visualdocdir.offline`, ENV-006) the rules of proclib.ts apply; on Linux
// the programs additionally run in an own network namespace with only `lo`,
// started through the bundled language server (`vdd-lsp --isolated`, ENV-007).
// VS Code itself and other extensions are not affected.
// dd:urn:uuid:73264fe1-a348-45a1-b236-7b19f0eb3525?rel=implement
// dd:urn:uuid:8d36c7ae-ec26-4db9-b91d-fadfe02c9eeb?rel=implement

import * as cp from 'child_process';
import * as vscode from 'vscode';

import { check, isUrl, Net, OfflineError, offlineEnv } from './proclib';

export { Net, OfflineError } from './proclib';

/** Whether the offline mode is on. */
export function offline(): boolean {
  return vscode.workspace.getConfiguration('visualdocdir').get<boolean>('offline', false);
}

let launcher: string | undefined;
let isolation: { ok: boolean; reason: string } | undefined;
let warned = false;

/** The language server binary; it starts programs isolated (`--isolated`). */
export function setLauncher(serverPath: string): void {
  launcher = serverPath;
  isolation = undefined;
}

/** Whether programs can run without network here (checked once). */
export function isolationAvailable(): { ok: boolean; reason: string } {
  if (process.platform !== 'linux') return { ok: false, reason: 'network namespaces exist only on Linux' };
  if (!launcher) return { ok: false, reason: 'language server not found' };
  if (!isolation) {
    const r = cp.spawnSync(launcher, ['--check-isolation'], { encoding: 'utf8', timeout: 10000, windowsHide: true });
    isolation = { ok: r.status === 0, reason: (r.stdout || r.stderr || String(r.error ?? '')).trim() };
  }
  return isolation;
}

interface Prepared {
  file: string;
  args: string[];
  env: NodeJS.ProcessEnv | undefined;
}

/** Applies the offline rules; throws OfflineError if the command is refused. */
function prepare(program: string, args: string[], net: Net, env: NodeJS.ProcessEnv | undefined): Prepared {
  // A DocDir import the user started: with network, also offline (ENV-006).
  if (!offline() || net === 'import') return { file: program, args, env };
  const checked = check(program, args, net, true, (env ?? process.env).DOCKER_HOST);
  const offEnv = offlineEnv(env ?? process.env) as NodeJS.ProcessEnv;
  const iso = isolationAvailable();
  if (iso.ok && launcher) return { file: launcher, args: ['--isolated', program, ...checked], env: offEnv };
  if (process.platform === 'linux' && !warned) {
    warned = true;
    void vscode.window.showWarningMessage(
      vscode.l10n.t('Offline mode: network isolation is not available ({0}). Builds still run without network, imports and web links stay off.', iso.reason),
    );
  }
  return { file: program, args: checked, env: offEnv };
}

/** Like child_process.spawn; throws OfflineError if the offline mode refuses it. */
export function spawn(program: string, args: string[], opts: cp.SpawnOptions = {}, net: Net = 'local'): cp.ChildProcess {
  const p = prepare(program, args, net, opts.env);
  return cp.spawn(p.file, p.args, { windowsHide: true, ...opts, env: p.env });
}

type ExecCallback = (err: Error | null, stdout: string, stderr: string) => void;

/** Like child_process.execFile with a string result; a refused command reports OfflineError to the callback. */
export function execFile(program: string, args: string[], opts: cp.ExecFileOptions, callback: ExecCallback, net: Net = 'local'): void {
  let p: Prepared;
  try {
    p = prepare(program, args, net, opts.env);
  } catch (e) {
    process.nextTick(() => callback(e as Error, '', ''));
    return;
  }
  cp.execFile(p.file, p.args, { windowsHide: true, ...opts, env: p.env, encoding: 'utf8' }, (err, stdout, stderr) => callback(err, String(stdout), String(stderr)));
}

/** Like execFile, with the output as a Buffer (binary files from Git). */
export function execFileBuffer(program: string, args: string[], opts: cp.ExecFileOptions, callback: (err: Error | null, stdout: Buffer) => void): void {
  let p: Prepared;
  try {
    p = prepare(program, args, 'local', opts.env);
  } catch (e) {
    process.nextTick(() => callback(e as Error, Buffer.alloc(0)));
    return;
  }
  cp.execFile(p.file, p.args, { windowsHide: true, ...opts, env: p.env, encoding: 'buffer' }, (err, stdout) => callback(err, stdout as Buffer));
}

/** Opens a file or URL outside VS Code; in the offline mode only files. */
export async function openExternal(uri: vscode.Uri): Promise<boolean> {
  if (offline() && isUrl(uri.toString())) {
    void vscode.window.showWarningMessage(vscode.l10n.t('Offline mode: {0} is not opened.', uri.toString(true)));
    return false;
  }
  return vscode.env.openExternal(uri);
}

/** Message of an error, with a hint for the offline mode. */
export function describe(e: unknown): string {
  if (e instanceof OfflineError) return vscode.l10n.t('Not possible in the offline mode (setting visualdocdir.offline): {0}', e.message);
  return e instanceof Error ? e.message : String(e);
}
