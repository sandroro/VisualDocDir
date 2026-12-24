// DocDir build from the editor (PRV-002): runs the DocDir pipeline of a
// document through Nix – natively (ENV-003) or in a Docker container with
// Nix (ENV-002) – shows progress and log, and opens the result.
//
// The working tree is copied to a staging directory first, so that new
// (untracked) and changed files are built as they are on disk.

import type { ChildProcess } from 'child_process';
import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import * as vscode from 'vscode';

import { BuildDiagnostic, parseAnnotations, parseBuildLog } from './buildlog';
import { extractBranch, IMPORT_VOLUME } from './importer';
import * as img from './imagelib';
import * as proc from './proc';
import { buildAlias, containerFlake, flakeImports } from './importlib';

export interface BuildFormat {
  stage: string;
  label: string;
}

/** DocDir pipeline stages offered for building. */
export function formats(): BuildFormat[] {
  return [
    { stage: 'html', label: vscode.l10n.t('HTML') },
    { stage: 'html-one', label: vscode.l10n.t('HTML (single file)') },
    { stage: 'pdf', label: vscode.l10n.t('PDF') },
    { stage: 'full', label: vscode.l10n.t('Full XML with revisions (for rev= checks)') },
    { stage: 'list', label: vscode.l10n.t('Element list (CSV/XLSX)') },
    { stage: 'log-annotations', label: vscode.l10n.t('Build annotations (CSV/XLSX)') },
  ];
}

/** Directories and files not needed by a DocDir build. */
const SKIP = new Set(['.git', 'node_modules', 'target', '.direnv', 'out', 'server']);

function skip(name: string): boolean {
  return SKIP.has(name) || name.startsWith('result') || name.endsWith('.vsix');
}

/** Nearest directory at or above `dir` with a `flake.nix`. */
export function flakeDir(dir: string): string | null {
  for (let d = dir; ; d = path.dirname(d)) {
    if (fs.existsSync(path.join(d, 'flake.nix'))) return d;
    if (path.dirname(d) === d) return null;
  }
}

/** Nix is installed, or the Docker daemon is reachable (not only the CLI). */
function available(cmd: 'nix' | 'docker'): Promise<boolean> {
  const args = cmd === 'docker' ? ['info', '--format', '{{.ServerVersion}}'] : ['--version'];
  return new Promise((resolve) => proc.execFile(cmd, args, { timeout: 20000 }, (err) => resolve(!err)));
}

/** Entry point of an image as JSON; undefined if it is not on this machine. */
function imageEntrypoint(image: string): Promise<string | undefined> {
  const args = ['image', 'inspect', '--format', '{{json .Config.Entrypoint}}', image];
  return new Promise((resolve) => proc.execFile('docker', args, { timeout: 20000 }, (err, stdout) => resolve(err ? undefined : stdout.trim())));
}

function copyTree(src: string, dst: string): void {
  fs.rmSync(dst, { recursive: true, force: true });
  fs.cpSync(src, dst, {
    recursive: true,
    filter: (p) => {
      const rel = path.relative(src, p);
      if (!rel) return true;
      if (rel.split(path.sep).slice(0, 2).join('/') === '.vdd/build') return false;
      return !skip(path.basename(p));
    },
  });
}

/**
 * Converts CRLF to LF in the text files of the staging copy: Windows
 * checkouts (e.g. the DocDir submodule with core.autocrlf) break DocDir's
 * shell scripts under Linux. Files with NUL bytes are binary and stay as they are.
 */
export function normalizeLineEndings(dir: string): number {
  let changed = 0;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) {
      changed += normalizeLineEndings(p);
      continue;
    }
    if (!e.isFile() || fs.statSync(p).size > 20 * 1024 * 1024) continue;
    const buf = fs.readFileSync(p);
    if (buf.includes(0) || !buf.includes('\r\n')) continue;
    // Byte-wise, so that the encoding of the file does not matter.
    const out = Buffer.alloc(buf.length);
    let n = 0;
    for (let i = 0; i < buf.length; i++) if (!(buf[i] === 0x0d && buf[i + 1] === 0x0a)) out[n++] = buf[i];
    fs.writeFileSync(p, out.subarray(0, n));
    changed++;
  }
  return changed;
}

function findOutput(dir: string, stage: string, alias: string): string | null {
  const want = stage === 'pdf' ? '.pdf' : stage === 'full' ? '.xml' : stage === 'list' || stage === 'log-annotations' ? '.xlsx' : '.html';
  const preferred = [`${alias}${want}`, 'index.html', 'fragment.full.xml'];
  const files: string[] = [];
  const walk = (d: string, depth: number) => {
    for (const e of fs.readdirSync(d, { withFileTypes: true })) {
      const p = path.join(d, e.name);
      if (e.isDirectory() && depth < 3 && !/^\.?annotations$/.test(e.name)) walk(p, depth + 1);
      else if (e.name.endsWith(want)) files.push(p);
    }
  };
  if (fs.existsSync(dir)) walk(dir, 0);
  // In the order of `preferred` (the document's own file first).
  for (const name of preferred) {
    const hit = files.find((f) => path.basename(f) === name);
    if (hit) return hit;
  }
  return files[0] ?? null;
}

/** Outcome of a build; `file` is the main output of a successful build. */
export interface BuildResult {
  status: 'ok' | 'failed' | 'cancelled' | 'not-started';
  file?: string;
  seconds: number;
  /** Errors of the log and build annotations (CHK-002). */
  diagnostics: BuildDiagnostic[];
  /** Directory with the output of the stage. */
  outDir?: string;
}

/**
 * DocDir's stage log-annotations fails with this jq error when the document
 * has no build message at all (`.annos.an` is null): no error of the document.
 */
const NO_MESSAGES = 'Cannot iterate over null';

export function noBuildMessages(log: string): boolean {
  return log.includes(NO_MESSAGES) && log.includes('log-annotations');
}

function stamp(): string {
  return new Date().toLocaleTimeString();
}

/** Builds stage `stage` of the document `alias` in `docDir`. */
export async function build(docDir: string, docAlias: string, stage: string, log: vscode.OutputChannel): Promise<BuildResult> {
  const alias = buildAlias(docDir, docAlias);
  const started = Date.now();
  let diagnostics: BuildDiagnostic[] = [];
  let outDirOf: string | undefined;
  const result = (status: BuildResult['status'], file?: string): BuildResult => ({
    status,
    file,
    seconds: Math.round((Date.now() - started) / 1000),
    diagnostics,
    outDir: outDirOf,
  });
  const config = vscode.workspace.getConfiguration('visualdocdir.build');
  const root = flakeDir(docDir);
  if (!root) {
    const create = vscode.l10n.t('New collection…');
    const pick = await vscode.window.showErrorMessage(
      vscode.l10n.t('No flake.nix found above {0}. DocDir builds documents of a collection (flake.nix).', docDir),
      create,
    );
    if (pick === create) await vscode.commands.executeCommand('visualdocdir.newCollection');
    return result('not-started');
  }
  const attr = config.get<string>('attribute', 'legacyPackages.x86_64-linux.doc.{alias}.{format}').replace('{alias}', alias).replace('{format}', stage);
  if (!/^[\w.-]+$/.test(attr)) {
    void vscode.window.showErrorMessage(vscode.l10n.t('Invalid build attribute: {0}', attr));
    return result('not-started');
  }

  let backend = config.get<string>('backend', 'auto');
  if (backend === 'auto') backend = (await available('nix')) ? 'nix' : (await available('docker')) ? 'docker' : '';
  if (!backend) {
    void vscode.window.showErrorMessage(
      vscode.l10n.t('Neither Nix nor a running Docker was found. Start Docker (e.g. Docker Desktop or Rancher Desktop), install Nix, or set visualdocdir.build.backend.'),
    );
    return result('not-started');
  }
  if (backend === 'docker' && !(await available('docker'))) {
    void vscode.window.showErrorMessage(vscode.l10n.t('Docker is not running. Please start Docker (e.g. Docker Desktop or Rancher Desktop) and build again.'));
    return result('not-started');
  }

  const outDir = path.join(root, '.vdd', 'build', `${alias}-${stage}`);
  outDirOf = outDir;
  // Build annotations are built along to show them at the fragments (CHK-002).
  const annotations = config.get<boolean>('collectAnnotations', true) && stage !== 'log-annotations';
  const annAttr = config
    .get<string>('attribute', 'legacyPackages.x86_64-linux.doc.{alias}.{format}')
    .replace('{alias}', alias)
    .replace('{format}', 'log-annotations');
  const staging = path.join(os.tmpdir(), `vdd-build-${alias}-${process.pid}`);
  // Offline (air-gapped network, ENV-001, ENV-006): only what is in the store or image.
  const offline = config.get<boolean>('offline', false) || proc.offline();
  const extra = [...config.get<string[]>('extraArgs', []), ...(offline ? ['--offline'] : [])];
  const useSubmodule = config.get<boolean>('useDocDirSubmodule', false) && fs.existsSync(path.join(root, 'external', 'DocDir', 'flake.nix'));

  log.clear();
  log.show(true);
  log.appendLine(`[VisualDocDir ${stamp()}] start: ${alias} – ${stage} (${backend})`);
  log.appendLine(`[VisualDocDir] ${root} → ${outDir}`);

  return vscode.window.withProgress(
    { location: vscode.ProgressLocation.Notification, title: vscode.l10n.t('DocDir build: {0} ({1})', alias, stage), cancellable: true },
    async (progress, token) => {
      progress.report({ message: vscode.l10n.t('copying working tree…') });
      copyTree(root, staging);
      const converted = normalizeLineEndings(staging);
      if (converted) log.appendLine(`[VisualDocDir ${stamp()}] ${converted} files converted from CRLF to LF for the build`);
      fs.mkdirSync(outDir, { recursive: true });

      // Imported data (IMP-005): local copy, data branch or Docker volume.
      const docker = backend === 'docker';
      if (docker) {
        const f = path.join(staging, 'flake.nix');
        const text = fs.readFileSync(f, 'utf8');
        const portable = containerFlake(text);
        if (portable !== text) fs.writeFileSync(f, portable);
      }
      const importArgs: string[] = [];
      let importVolume = false;
      for (const imp of flakeImports(fs.readFileSync(path.join(root, 'flake.nix'), 'utf8'))) {
        const rel = `.vdd/import/${imp.alias}/data`;
        const local = path.join(staging, ...rel.split('/'));
        const inside = (r: string) => (docker ? `path:/work/${r}` : `path:${path.join(staging, ...r.split('/'))}`);
        let source: string | null = null;
        if (fs.existsSync(path.join(local, 'inputs.json'))) source = inside(rel);
        else if (imp.storage === 'volume' && docker) {
          importVolume = true;
          source = `path:/import/${imp.alias}`;
        } else if (await extractBranch(root, imp.input, local).catch(() => false)) source = inside(rel);
        if (!source) {
          if (imp.alias === alias) {
            void vscode.window.showErrorMessage(vscode.l10n.t('{0} has no imported data yet. Run the import first (command "Run import").', alias));
            fs.rmSync(staging, { recursive: true, force: true });
            return result('not-started');
          }
          // Other documents of the collection still build.
          const empty = '.vdd/import-empty';
          fs.mkdirSync(path.join(staging, ...empty.split('/')), { recursive: true });
          source = inside(empty);
        }
        log.appendLine(`[VisualDocDir] import ${imp.input}: ${source}`);
        importArgs.push('--override-input', imp.input, source);
      }

      let text = '';
      let child: ChildProcess | undefined;
      const container = `vdd-build-${process.pid}-${Date.now()}`;
      token.onCancellationRequested(() => {
        if (backend === 'docker') proc.execFile('docker', ['kill', container], {}, () => {});
        child?.kill();
      });
      /**
       * Runs a process, streams its output into the log; resolves with the
       * exit code. With `quiet` the output goes to `quiet` instead.
       */
      const run = (cmd: string, args: string[], cwd?: string, quiet?: (s: string) => void): Promise<number> =>
        new Promise((resolve) => {
          try {
            child = proc.spawn(cmd, args, { cwd });
          } catch (e) {
            log.appendLine(`[VisualDocDir] ${proc.describe(e)}`);
            resolve(-1);
            return;
          }
          const onData = (d: Buffer) => {
            const s = d.toString();
            if (quiet) return quiet(s);
            text += s;
            log.append(s);
          };
          child.stdout?.on('data', onData);
          child.stderr?.on('data', onData);
          child.on('error', (e) => {
            log.appendLine(String(e));
            resolve(-1);
          });
          child.on('close', (c) => resolve(c ?? -1));
        });

      progress.report({ message: vscode.l10n.t('building (see output "VisualDocDir Build")…') });
      const annDir = backend === 'nix' ? path.join(outDir, 'annotations') : path.join(outDir, '.annotations');
      let code: number;
      if (backend === 'nix') {
        const nixArgs = (a: string, link: string) => {
          const args = ['--extra-experimental-features', 'nix-command flakes', 'build', `path:${staging}#${a}`, '-L', '--out-link', link];
          if (useSubmodule) args.push('--override-input', 'docdir', `path:${path.join(staging, 'external', 'DocDir')}`);
          return [...args, ...importArgs, ...extra];
        };
        code = await run('nix', nixArgs(attr, path.join(outDir, 'result')), staging);
        if (code === 0 && annotations && !token.isCancellationRequested) {
          // Built quietly: DocDir's stage fails on a document without any
          // build message, which is no error of the document (CHK-002).
          let annLog = '';
          if ((await run('nix', nixArgs(annAttr, annDir), staging, (t) => (annLog += t))) !== 0) {
            if (noBuildMessages(annLog)) log.appendLine(vscode.l10n.t('[VisualDocDir] No build messages: the document builds without warnings.'));
            else {
              text += annLog;
              log.append(annLog);
              log.appendLine('[VisualDocDir] build annotations are not available (stage log-annotations)');
            }
          }
        }
      } else {
        // DocDir's own image has everything but another layout (imagelib.ts).
        const { sq } = img;
        const read = (f: string) => (fs.existsSync(path.join(root, f)) ? fs.readFileSync(path.join(root, f), 'utf8') : '');
        const attribute = config.get<string>('attribute', img.ATTRIBUTE);
        const byToml = attribute === img.ATTRIBUTE && img.tomlLists(read('docdir.toml'), alias);
        const fitting = !useSubmodule && img.fits(read('flake.lock'), read('flake.nix'), byToml);
        const { image, docdir: docdirImage } = await img.choose(config.get<string>('dockerImage', img.AUTO), fitting, imageEntrypoint);
        const override = (docdirImage ? img.flakeOverrides(useSubmodule) : useSubmodule ? ` --override-input docdir path:/work/external/DocDir` : '') + importArgs.map((a) => ` ${sq(a)}`).join('');
        const nix = (s: string, a: string, link: string) => {
          const target = docdirImage && byToml ? img.tomlTarget(alias, s) : `${sq(`path:/work#${a}`)}${override}`;
          return `nix --extra-experimental-features 'nix-command flakes' --option sandbox false build ${target} -L --out-link ${link} ${extra.map(sq).join(' ')}`;
        };
        const script = [
          'set -e',
          // DocDir's image has an empty /work already.
          'mkdir -p /work && cp -r /src/. /work/',
          // Windows bind mounts mark every file executable; redo would then run
          // `.do` files directly instead of with sh. Keep it only for scripts.
          `find /work -type f -perm -u+x | while IFS= read -r f; do head -c 2 "$f" | grep -q '^#!' || chmod a-x "$f"; done`,
          'cd /work',
          docdirImage ? img.SETUP : 'true',
          nix(stage, attr, 'result'),
          'rm -rf /out/* /out/.[!.]* 2>/dev/null || true',
          'cp -rL result/. /out/',
          // Build annotations (CHK-002); their absence does not fail the build.
          // Built quietly: DocDir's stage fails on a document without any build message.
          annotations
            ? `if ${nix('log-annotations', annAttr, 'annotations')} >/tmp/ann.log 2>&1; then mkdir -p /out/.annotations && cp -rL annotations/. /out/.annotations/; elif grep -q ${sq(NO_MESSAGES)} /tmp/ann.log; then echo ${sq(vscode.l10n.t('[VisualDocDir] No build messages: the document builds without warnings.'))}; else cat /tmp/ann.log; echo '[VisualDocDir] build annotations are not available (stage log-annotations)'; fi`
            : 'true',
        ].join('\n');
        const volume = config.get<string>('nixStoreVolume', 'vdd-nix');
        // A store volume would hide the tools of DocDir's image.
        const mounts = volume && !docdirImage ? ['-v', `${volume}:/nix`] : [];
        if (proc.offline()) log.appendLine(`[VisualDocDir] offline mode: container without network, image ${image} must be available locally (docker load)`);
        log.appendLine(`[VisualDocDir] Docker image ${image}${docdirImage ? ' (DocDir with all tools, without the store volume)' : ''}`);
        if (importVolume) mounts.push('-v', `${IMPORT_VOLUME}:/import:ro`);
        code = await run('docker', ['run', '--rm', '--name', container, ...mounts, '-v', `${staging}:/src:ro`, '-v', `${outDir}:/out`, '--entrypoint', 'sh', image, '-c', script]);
        if (code !== 0 && offline && img.missingOffline(text)) {
          log.appendLine(
            vscode.l10n.t(
              '[VisualDocDir] Something the build needs is missing in the offline mode. Run "docker pull {0}" once with network (or load the image with "docker load") and set visualdocdir.build.dockerImage to "auto".',
              img.DOCDIR_IMAGE,
            ),
          );
        }
      }
      fs.rmSync(staging, { recursive: true, force: true });
      if (token.isCancellationRequested) {
        log.appendLine(`[VisualDocDir ${stamp()}] cancelled`);
        return result('cancelled');
      }

      // Errors of the log and build annotations at the fragments (CHK-002).
      diagnostics = parseBuildLog(text, root);
      const annCsv = path.join(annDir, 'out.csv');
      const csv = stage === 'log-annotations' ? path.join(backend === 'nix' ? path.join(outDir, 'result') : outDir, 'out.csv') : annCsv;
      if (code === 0 && fs.existsSync(csv)) diagnostics.push(...parseAnnotations(fs.readFileSync(csv, 'utf8')));
      if (diagnostics.length) log.appendLine(`[VisualDocDir] ${diagnostics.length} messages assigned to elements (see Problems)`);

      if (code !== 0) {
        log.appendLine(`[VisualDocDir ${stamp()}] failed (exit code ${code})`);
        return result('failed');
      }
      const out = backend === 'nix' ? path.join(outDir, 'result') : outDir;
      const main = findOutput(out, stage, alias);
      // Read by htmlBuild: objects changed after this are outdated (EDT-008).
      fs.writeFileSync(`${outDir}.time`, `${started}\n`);
      log.appendLine(`[VisualDocDir ${stamp()}] finished: ${main ?? out}`);
      return result('ok', main ?? out);
    },
  );
}

/**
 * Opens a build result: HTML and PDF externally, other files in the editor.
 * In the offline mode HTML opens in the DocDir view, whose content security
 * policy loads nothing from outside (a browser would load external images).
 */
export async function openResult(file: string): Promise<void> {
  if (proc.offline() && /\.html$/i.test(file)) await vscode.commands.executeCommand('visualdocdir.showHtml', file);
  else if (/\.(html|pdf|xlsx|csv)$/i.test(file)) await proc.openExternal(vscode.Uri.file(file));
  else if (fs.statSync(file).isDirectory()) await vscode.commands.executeCommand('revealFileInOS', vscode.Uri.file(file));
  else await vscode.window.showTextDocument(vscode.Uri.file(file));
}
