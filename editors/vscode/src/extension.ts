// VisualDocDir for VS Code: language client for vdd-lsp, visual editor and
// commands for new documents and collections.

import * as fs from 'fs';
import * as path from 'path';
import * as vscode from 'vscode';
import { LanguageClient, LanguageClientOptions, ServerOptions } from 'vscode-languageclient/node';

import { build, formats, openResult } from './build';
import { hidesLinkCompletion, registerCodeLinkSearch, setCodeExtensions } from './codeLinks';
import { showHtmlFile } from './docdirView';
import { EditorPanel } from './editorPanel';
import { askSecrets, forgetSecrets, ImportFrame, runImport, saveSource, sources } from './importer';
import { gathersDoors, ImportSource } from './importlib';
import { executePlan, Plan, snapshot } from './plan';
import * as proc from './proc';

/** Files of a DocDir fragment directory handled by the language server. */
const FRAGMENT_FILES =
  '**/{text.md,text.txt,text.csv,text.row.csv,text.item.md,text.jira,reference.txt,relations.list,relations.json,name.txt,meta.yaml,meta.json,alias.txt,type.txt}';

let client: LanguageClient | undefined;

function serverPath(context: vscode.ExtensionContext): string {
  const configured = vscode.workspace.getConfiguration('visualdocdir').get<string>('server.path');
  if (configured) {
    return configured;
  }
  const exe = process.platform === 'win32' ? 'vdd-lsp.exe' : 'vdd-lsp';
  const bundled = context.asAbsolutePath(path.join('server', exe));
  if (!fs.existsSync(bundled)) return exe; // fall back to PATH
  if (process.platform !== 'win32') {
    // A VSIX packaged on Windows carries no execute bit (PLT-005).
    try {
      fs.accessSync(bundled, fs.constants.X_OK);
    } catch {
      fs.chmodSync(bundled, 0o755);
    }
  }
  return bundled;
}

/** Source files searched for DocDir links in comments (TRC-006); same default as vdd-core. */
const CODE_EXTENSIONS = ["rs", "ts", "tsx", "js", "jsx", "mjs", "cjs", "py", "java", "kt", "c", "h", "cc", "cpp", "hpp", "cs", "go", "nix", "sh", "bash", "ps1", "jq", "xsl", "xslt", "lua", "rb", "swift", "scala", "sql", "vue"];

/** Build settings that decide which DocDir is used (CHK-005), for the server. */
function docdirSettings(): Record<string, unknown> {
  const c = vscode.workspace.getConfiguration('visualdocdir.build');
  return {
    backend: c.get<string>('backend', 'auto'),
    dockerImage: c.get<string>('dockerImage', 'auto'),
    attribute: c.get<string>('attribute', ''),
    useDocDirSubmodule: c.get<boolean>('useDocDirSubmodule', false),
    extraArgs: c.get<string[]>('extraArgs', []),
  };
}

async function start(context: vscode.ExtensionContext): Promise<void> {
  const config = vscode.workspace.getConfiguration('visualdocdir');
  const codeLinks = config.get<boolean>('code.links', true);
  const codeExtensions = config.get<string[]>('code.extensions', []).filter((e) => /^\w+$/.test(e));
  const exts = codeExtensions.length ? codeExtensions : CODE_EXTENSIONS;
  setCodeExtensions(exts, codeLinks);
  const server = serverPath(context);
  // The server also starts the extension's programs without network (ENV-007).
  proc.setLauncher(server);
  const serverOptions: ServerOptions = { command: server, args: [] };
  const clientOptions: LanguageClientOptions = {
    documentSelector: [
      { scheme: 'file', pattern: FRAGMENT_FILES },
      // Source code with DocDir links in comments (TRC-006).
      ...(codeLinks ? [{ scheme: 'file', pattern: `**/*.{${exts.join(',')}}` }] : []),
    ],
    initializationOptions: {
      externalUrns: config.get<string[]>('externalUrns', []),
      additionalRoots: config.get<string[]>('additionalRoots', []),
      revisionFiles: config.get<string[]>('revisionFiles', []),
      // Document templates shipped with the extension (SCH-005).
      templateDirs: [context.asAbsolutePath('templates')],
      // Personal configuration folders with templates/ and types/ (SCH-008).
      configDirs: config.get<string[]>('configDirs', []),
      codeLinks,
      codeExtensions: exts,
      docdir: docdirSettings(),
      // Structure commands are for editors without the visual editor (PLT-003).
      structureCommands: false,
    },
    middleware: {
      // In source code the link search replaces the suggest widget (TRC-006).
      provideCompletionItem: (document, position, ctx, token, next) =>
        hidesLinkCompletion(document) ? undefined : next(document, position, ctx, token),
    },
    synchronize: {
      // Structure changes (new/removed fragments) outside open editors.
      fileEvents: vscode.workspace.createFileSystemWatcher('**/*'),
    },
  };
  client = new LanguageClient('visualdocdir', 'VisualDocDir', serverOptions, clientOptions);
  await client.start();
}

interface ArticleInfo {
  alias: string;
  name: string;
  dir: string;
  external: boolean;
  /** Imported content (Jira), opened read only. */
  imported?: boolean;
}

/** Opens the visual editor for `uri`, the active file, or a chosen document. */
async function openEditor(context: vscode.ExtensionContext, uri?: vscode.Uri): Promise<void> {
  if (!client) return;
  let target = uri ?? vscode.window.activeTextEditor?.document.uri;
  if (!target || target.scheme !== 'file') {
    const articles = await client.sendRequest<ArticleInfo[]>('vdd/articles', {});
    const pick = await vscode.window.showQuickPick(
      articles
        .filter((a) => !a.external || a.imported)
        .map((a) => ({
          label: a.name,
          description: a.imported ? `${a.alias} · ${vscode.l10n.t('imported, read only')}` : a.alias,
          detail: vscode.workspace.asRelativePath(a.dir),
          dir: a.dir,
        })),
      { placeHolder: vscode.l10n.t('Choose a DocDir document') },
    );
    if (!pick) return;
    target = vscode.Uri.file(pick.dir);
  }
  await EditorPanel.open(context, client, target);
}

interface TemplateInfo {
  name: string;
  description: string;
  schemas: string[];
  dir: string;
  builtin: boolean;
}

/** Alias from a title like vdd-core: CamelCase, ASCII, at most 24 characters. */
function aliasFromTitle(title: string): string {
  const map: Record<string, string> = { ä: 'ae', ö: 'oe', ü: 'ue', Ä: 'Ae', Ö: 'Oe', Ü: 'Ue', ß: 'ss' };
  let out = '';
  for (const word of title.split(/[^\p{L}\p{N}]+/u)) {
    const w = [...word].map((c) => map[c] ?? (/[A-Za-z0-9]/.test(c) ? c : '')).join('');
    if (!w) continue;
    const cap = w[0].toUpperCase() + w.slice(1);
    if (out && out.length + cap.length > 24) break;
    out += cap;
  }
  return out.slice(0, 24) || 'Dokument';
}

async function runPlan(plan: Plan): Promise<void> {
  // Atomic (NFR-002): check against the disk, roll back on errors.
  await client?.sendRequest('vdd/checkPlan', plan);
  await executePlan(plan, await snapshot(plan));
  await client?.sendNotification('vdd/reload');
}

async function pickFolder(title: string, uri?: vscode.Uri): Promise<vscode.Uri | undefined> {
  if (uri) return uri;
  const picked = await vscode.window.showOpenDialog({
    canSelectFolders: true,
    canSelectFiles: false,
    canSelectMany: false,
    openLabel: title,
    defaultUri: vscode.workspace.workspaceFolders?.[0]?.uri,
  });
  return picked?.[0];
}

/** New document from a template (STR-008, SCH-005, SCH-006). */
async function newDocument(context: vscode.ExtensionContext, folder?: vscode.Uri): Promise<void> {
  if (!client) return;
  const templates = await client.sendRequest<TemplateInfo[]>('vdd/templates', {});
  const t = await vscode.window.showQuickPick(
    templates.map((x) => ({
      label: x.name,
      description: x.builtin ? vscode.l10n.t('shipped') : vscode.l10n.t('project template'),
      detail: x.description,
      template: x,
    })),
    { placeHolder: vscode.l10n.t('Choose a template') },
  );
  if (!t) return;
  const parent = await pickFolder(vscode.l10n.t('Create document here'), folder);
  if (!parent) return;
  const title = await vscode.window.showInputBox({ prompt: vscode.l10n.t('Title of the document'), value: t.template.name });
  if (!title) return;
  const alias = await vscode.window.showInputBox({
    prompt: vscode.l10n.t('Alias (directory name, unique in the collection)'),
    value: aliasFromTitle(title),
    validateInput: (v) => (/^[A-Za-z0-9][\w-]*$/.test(v) ? undefined : vscode.l10n.t('Letters, digits, - and _ only')),
  });
  if (!alias) return;
  try {
    const plan = await client.sendRequest<Plan>('vdd/planFromTemplate', { template: t.template.dir, parent: parent.fsPath, alias, title });
    await runPlan(plan);
    if (plan.focus) await EditorPanel.open(context, client, vscode.Uri.file(plan.focus));
  } catch (e) {
    void vscode.window.showErrorMessage(e instanceof Error ? e.message : String(e));
  }
}

/** New collection: folder with flake.nix maintained by VisualDocDir (STR-008). */
async function newCollection(context: vscode.ExtensionContext): Promise<void> {
  if (!client) return;
  const base = await pickFolder(vscode.l10n.t('Create collection in this folder'));
  if (!base) return;
  const name = await vscode.window.showInputBox({ prompt: vscode.l10n.t('Name of the collection (new subfolder)') });
  if (!name) return;
  const dir = vscode.Uri.joinPath(base, aliasFromTitle(name));
  try {
    await runPlan(await client.sendRequest<Plan>('vdd/planNewCollection', { dir: dir.fsPath, name }));
    const first = vscode.l10n.t('Create first document');
    if ((await vscode.window.showInformationMessage(vscode.l10n.t('Collection {0} created.', name), first)) === first) {
      await newDocument(context, dir);
    }
  } catch (e) {
    void vscode.window.showErrorMessage(e instanceof Error ? e.message : String(e));
  }
}

/** Renames a fragment directory with git mv (quick fix for duplicate aliases, CHK-003). */
async function renameFragment(from: string, to: string): Promise<void> {
  await runPlan({ edits: [], renames: [[from, to]], creates: [], deletes: [], lineage: [], lineageFile: null, focus: to });
}

let buildLog: vscode.OutputChannel | undefined;

/** Registration of a document in its collection (STR-017). */
interface Registration {
  flake: string;
  alias: string;
  registered: boolean;
}

/**
 * A document copied into a collection is missing in its flake.nix, and Nix
 * would only report a missing attribute: offer to register it (STR-017).
 * True if the build can go on.
 */
async function ensureRegistered(dir: string): Promise<boolean> {
  if (!client) return false;
  let reg: Registration | null;
  try {
    reg = await client.sendRequest<Registration | null>('vdd/registration', { dir });
  } catch {
    return true;
  }
  if (!reg || reg.registered) return true;
  const register = vscode.l10n.t('Register and build');
  const pick = await vscode.window.showWarningMessage(
    vscode.l10n.t('The document {0} is not registered in the collection ({1}), so DocDir cannot build it. Register it now?', reg.alias, reg.flake),
    register,
  );
  if (pick !== register) return false;
  try {
    await runPlan(await client.sendRequest<Plan>('vdd/planRegisterDocument', { dir }));
  } catch (e) {
    void vscode.window.showErrorMessage(e instanceof Error ? e.message : String(e));
    return false;
  }
  return true;
}

/** DocDir build of the document containing `uri` (PRV-002). */
async function buildDocument(uri?: vscode.Uri, stage?: string): Promise<void> {
  if (!client) return;
  const target = uri ?? vscode.window.activeTextEditor?.document.uri;
  let doc: { alias: string; dir: string } | null = null;
  if (target?.scheme === 'file') doc = await client.sendRequest('vdd/document', { uri: target.toString() });
  if (!doc) {
    const articles = await client.sendRequest<ArticleInfo[]>('vdd/articles', {});
    const pick = await vscode.window.showQuickPick(
      articles.filter((a) => !a.external).map((a) => ({ label: a.name, description: a.alias, alias: a.alias, dir: a.dir })),
      { placeHolder: vscode.l10n.t('Choose a DocDir document') },
    );
    if (!pick) return;
    doc = { alias: pick.alias, dir: pick.dir };
  }
  if (!stage) {
    const pick = await vscode.window.showQuickPick(
      formats().map((f) => ({ label: f.label, description: f.stage, stage: f.stage })),
      { placeHolder: vscode.l10n.t('Output of the DocDir build for {0}', doc.alias) },
    );
    if (!pick) return;
    stage = pick.stage;
  }
  if (!(await ensureRegistered(doc.dir))) return;
  buildLog ??= vscode.window.createOutputChannel('VisualDocDir Build');
  const log = buildLog;
  const what = `${doc.alias} (${stage})`;

  // Status bar: running with elapsed time, then the outcome (stays until the next build).
  buildStatus ??= vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 50);
  const status = buildStatus;
  const started = Date.now();
  const elapsed = () => {
    const s = Math.round((Date.now() - started) / 1000);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
  };
  status.text = `$(sync~spin) DocDir ${what} ${elapsed()}`;
  status.tooltip = vscode.l10n.t('DocDir build running – click for the log');
  status.command = 'visualdocdir.showBuildLog';
  status.backgroundColor = undefined;
  status.show();
  const timer = setInterval(() => (status.text = `$(sync~spin) DocDir ${what} ${elapsed()}`), 1000);
  EditorPanel.notifyBuild(doc.dir, 'running', what);
  // Messages of the previous build are out of date (CHK-002).
  await client.sendNotification('vdd/buildDiagnostics', { items: [] });
  EditorPanel.buildMessages(doc.dir, []);

  let result;
  try {
    result = await build(doc.dir, doc.alias, stage, log);
  } finally {
    clearInterval(timer);
  }
  const time = elapsed();
  if (result.diagnostics.length) await client.sendNotification('vdd/buildDiagnostics', { items: result.diagnostics });
  EditorPanel.buildMessages(doc.dir, result.diagnostics);
  const messages = result.diagnostics.length
    ? vscode.l10n.t(' {0} messages at the elements (Problems view).', result.diagnostics.length)
    : '';
  if (result.status === 'not-started') {
    status.hide();
    EditorPanel.notifyBuild(doc.dir, 'cancelled', what);
    return;
  }
  if (result.status !== 'ok' || !result.file) {
    const failed = result.status === 'failed';
    status.text = failed ? `$(error) DocDir ${what} ${time}` : `$(circle-slash) DocDir ${what}`;
    status.tooltip = failed ? vscode.l10n.t('DocDir build failed – click for the log') : vscode.l10n.t('DocDir build cancelled');
    status.backgroundColor = failed ? new vscode.ThemeColor('statusBarItem.errorBackground') : undefined;
    status.command = 'visualdocdir.showBuildLog';
    EditorPanel.notifyBuild(doc.dir, failed ? 'failed' : 'cancelled', what);
    if (failed) {
      const show = vscode.l10n.t('Show log');
      const problems = vscode.l10n.t('Show problems');
      void vscode.window
        .showErrorMessage(vscode.l10n.t('DocDir build of {0} failed after {1}.', what, time) + messages, show, ...(messages ? [problems] : []))
        .then((pick) => {
          if (pick === show) log.show();
          if (pick === problems) void vscode.commands.executeCommand('workbench.actions.view.problems');
        });
    }
    return;
  }
  const file = result.file;
  status.text = `$(check) DocDir ${what} ${time}`;
  status.tooltip = vscode.l10n.t('DocDir build finished – click to open {0}', file);
  status.command = { title: 'open', command: 'visualdocdir.openBuildResult', arguments: [file] };
  EditorPanel.notifyBuild(doc.dir, 'finished', what);
  EditorPanel.buildFinished(doc.dir);
  // New revisions for the rev= check (REF-008).
  if (stage === 'full') await client.sendNotification('vdd/reload');
  const open = vscode.l10n.t('Open');
  const folder = vscode.l10n.t('Show folder');
  // Not awaited: callers (e.g. the DocDir view) continue right away.
  void vscode.window.showInformationMessage(vscode.l10n.t('DocDir build of {0} finished after {1}.', what, time) + messages, open, folder).then(async (pick) => {
    if (pick === open) await openResult(file);
    if (pick === folder) await vscode.commands.executeCommand('revealFileInOS', vscode.Uri.file(file));
  });
}

let buildStatus: vscode.StatusBarItem | undefined;
let importLog: vscode.OutputChannel | undefined;

/**
 * Windows firewall rule for the bundled language server only (ENV-008): the
 * script asks for administrator rights (UAC); VS Code and other programs
 * keep their network.
 */
async function firewall(context: vscode.ExtensionContext): Promise<void> {
  if (process.platform !== 'win32') {
    void vscode.window.showInformationMessage(vscode.l10n.t('Firewall rules are for Windows. On Linux the language server runs without network anyway.'));
    return;
  }
  const script = context.asAbsolutePath(path.join('firewall', 'vdd-firewall.ps1'));
  const server = serverPath(context);
  if (!path.isAbsolute(server)) {
    void vscode.window.showErrorMessage(vscode.l10n.t('Language server {0} not found.', server));
    return;
  }
  const out = await new Promise<string>((resolve) =>
    proc.execFile('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', script, '-Program', server], {}, (err, stdout, stderr) =>
      resolve(err ? `ERROR ${stderr || err.message}` : stdout),
    ),
  );
  if (out.startsWith('ERROR')) void vscode.window.showErrorMessage(vscode.l10n.t('Firewall rule not set: {0}', out.slice(6).trim()));
  else void vscode.window.showInformationMessage(vscode.l10n.t('Windows firewall: no network for {0}. Other programs are not affected.', server));
}

/** Collections (flake.nix maintained by VisualDocDir) in the workspace. */
async function collections(): Promise<string[]> {
  const files = await vscode.workspace.findFiles('**/flake.nix', '**/{node_modules,external,target,.vdd}/**', 50);
  const out: string[] = [];
  for (const f of files) {
    const text = Buffer.from(await vscode.workspace.fs.readFile(f)).toString('utf8');
    if (text.includes('# vdd:documents:end')) out.push(path.dirname(f.fsPath));
  }
  return out.sort();
}

function gitRemote(root: string): Promise<string | undefined> {
  return new Promise((resolve) =>
    proc.execFile('git', ['remote', 'get-url', 'origin'], { cwd: root }, (err, out) => resolve(err ? undefined : out.trim() || undefined)),
  );
}

/** Sets up a Jira import in a collection (IMP-002, IMP-005). */
async function addImport(context: vscode.ExtensionContext): Promise<void> {
  if (!client) return;
  const colls = await collections();
  if (!colls.length) {
    const create = vscode.l10n.t('New collection…');
    if ((await vscode.window.showErrorMessage(vscode.l10n.t('Imports belong to a collection (flake.nix maintained by VisualDocDir); there is none in the workspace.'), create)) === create) {
      await vscode.commands.executeCommand('visualdocdir.newCollection');
    }
    return;
  }
  const root =
    colls.length === 1
      ? colls[0]
      : (await vscode.window.showQuickPick(colls.map((c) => ({ label: path.basename(c), detail: c, dir: c })), { placeHolder: vscode.l10n.t('Collection for the import') }))?.dir;
  if (!root) return;
  const kind = await vscode.window.showQuickPick(
    [
      { label: 'Jira', detail: vscode.l10n.t('Issues of a (self-hosted) Jira via DocDir\'s gather-jira'), source: 'jira' as const },
      { label: 'DOORS', detail: vscode.l10n.t('A DOORS module gathered by DocDir (gather-doors, usually its gather service)'), source: 'doors' as const },
    ],
    { placeHolder: vscode.l10n.t('Import from') },
  );
  if (!kind) return;
  if (kind.source === 'doors') return addDoorsImport(context, root);
  const name = await vscode.window.showInputBox({
    prompt: vscode.l10n.t('Name of the import document (alias)'),
    value: 'Jira',
    validateInput: (v) => (/^[A-Za-z0-9][\w-]*$/.test(v) ? undefined : vscode.l10n.t('Letters, digits, - and _ only')),
  });
  if (!name) return;
  const title = await vscode.window.showInputBox({ prompt: vscode.l10n.t('Title of the import document'), value: vscode.l10n.t('Jira issues') });
  if (title === undefined) return;
  const url = await vscode.window.showInputBox({
    prompt: vscode.l10n.t('Jira server URL (self-hosted too), e.g. https://jira.example.org'),
    ignoreFocusOut: true,
    validateInput: (v) => {
      try {
        return /^https?:$/.test(new URL(v).protocol) ? undefined : vscode.l10n.t('http(s) URL expected');
      } catch {
        return vscode.l10n.t('http(s) URL expected');
      }
    },
  });
  if (!url) return;
  const jql = await vscode.window.showInputBox({ prompt: vscode.l10n.t('JQL query, e.g. project = ABC'), ignoreFocusOut: true });
  if (!jql) return;
  const auth = await vscode.window.showQuickPick(
    [
      { label: vscode.l10n.t('User and password or API token'), auth: 'password' as const },
      { label: vscode.l10n.t('Personal access token'), auth: 'token' as const },
      { label: vscode.l10n.t('No authentication'), auth: 'none' as const },
    ],
    { placeHolder: vscode.l10n.t('Authentication at {0}', url) },
  );
  if (!auth) return;
  let user: string | undefined;
  if (auth.auth === 'password') {
    user = await vscode.window.showInputBox({ prompt: vscode.l10n.t('User name'), ignoreFocusOut: true });
    if (!user) return;
  }
  const storage = await vscode.window.showQuickPick(
    [
      { label: vscode.l10n.t('Data branch (DocDir workflow)'), detail: vscode.l10n.t('Commits the data to branch data/jira-{0}; push it for others and CI.', name), storage: 'branch' as const },
      { label: vscode.l10n.t('Local directory'), detail: vscode.l10n.t('.vdd/import/{0}/data, not versioned', name), storage: 'local' as const },
      { label: vscode.l10n.t('Docker volume'), detail: vscode.l10n.t('Volume {0} of the build backend', 'vdd-import'), storage: 'volume' as const },
    ],
    { placeHolder: vscode.l10n.t('Where should the imported data be kept?') },
  );
  if (!storage) return;
  const src: ImportSource = { name, kind: 'jira', url: url.replace(/\/+$/, ''), jql, auth: auth.auth, ...(user ? { user } : {}) };
  try {
    const plan = await client.sendRequest<Plan>('vdd/planImport', {
      root,
      kind: 'jira',
      alias: name,
      title,
      storage: storage.storage,
      repoUrl: storage.storage === 'branch' ? await gitRemote(root) : undefined,
    });
    await runPlan(plan);
  } catch (e) {
    void vscode.window.showErrorMessage(e instanceof Error ? e.message : String(e));
    return;
  }
  await saveSource(src);
  if (!(await askSecrets(context, src))) return;
  const now = vscode.l10n.t('Import now');
  const more = vscode.l10n.t('Certificates and proxy…');
  const pick = await vscode.window.showInformationMessage(
    vscode.l10n.t('Import {0} set up. Certificates and proxy can be added in the settings (visualdocdir.import.sources).', name),
    now,
    more,
  );
  if (pick === now) await importNow(context, name);
  if (pick === more) await vscode.commands.executeCommand('workbench.action.openWorkspaceSettingsFile');
}

/** Connects a DOORS module gathered by DocDir (IMP-001, IMP-005, IMP-006). */
async function addDoorsImport(context: vscode.ExtensionContext, root: string): Promise<void> {
  if (!client) return;
  const name = await vscode.window.showInputBox({
    prompt: vscode.l10n.t('Name of the import document (alias)'),
    value: 'Doors',
    validateInput: (v) => (/^[A-Za-z0-9][\w-]*$/.test(v) ? undefined : vscode.l10n.t('Letters, digits, - and _ only')),
  });
  if (!name) return;
  const module = await vscode.window.showInputBox({
    prompt: vscode.l10n.t('Directory of the module in the gathered data (e.g. the module id; empty: the data itself)'),
    ignoreFocusOut: true,
    validateInput: (v) => (/\.\.|["\\$]/.test(v) ? vscode.l10n.t('No .., quotes, backslashes or $') : undefined),
  });
  if (module === undefined) return;
  const storage = await vscode.window.showQuickPick(
    [
      { label: vscode.l10n.t('Data branch (DocDir workflow)'), detail: vscode.l10n.t('DocDir\'s gather-doors service pushes data/doors-{0}; VisualDocDir fetches it.', name), storage: 'branch' as const },
      { label: vscode.l10n.t('Local directory'), detail: vscode.l10n.t('.vdd/import/{0}/data, not versioned', name), storage: 'local' as const },
      { label: vscode.l10n.t('Docker volume'), detail: vscode.l10n.t('Volume {0} of the build backend', 'vdd-import'), storage: 'volume' as const },
    ],
    { placeHolder: vscode.l10n.t('Where should the imported data be kept?') },
  );
  if (!storage) return;
  try {
    const plan = await client.sendRequest<Plan>('vdd/planImport', {
      root,
      kind: 'doors',
      alias: name,
      title: name,
      storage: storage.storage,
      module,
      repoUrl: storage.storage === 'branch' ? await gitRemote(root) : undefined,
    });
    await runPlan(plan);
  } catch (e) {
    void vscode.window.showErrorMessage(e instanceof Error ? e.message : String(e));
    return;
  }
  await saveSource({ name, kind: 'doors', auth: 'none' });
  const now = vscode.l10n.t('Import now');
  const more = vscode.l10n.t('Run gather-doors here…');
  const pick = await vscode.window.showInformationMessage(
    vscode.l10n.t('DOORS import {0} set up. The data comes from DocDir\'s gather service (branch data/doors-{0}); to run gather-doors here instead, add dataserver, licenseserver, user and modules in visualdocdir.import.sources.', name),
    now,
    more,
  );
  if (pick === now) await importNow(context, name);
  if (pick === more) await vscode.commands.executeCommand('workbench.action.openWorkspaceSettingsFile');
}

async function pickImport(name?: string): Promise<{ frame: ImportFrame; src: ImportSource | undefined } | undefined> {
  if (!client) return;
  const frames = await client.sendRequest<ImportFrame[]>('vdd/imports', {});
  const configured = sources();
  if (!frames.length) {
    const add = vscode.l10n.t('Set up import…');
    if ((await vscode.window.showInformationMessage(vscode.l10n.t('There is no import in the workspace yet.'), add)) === add) {
      await vscode.commands.executeCommand('visualdocdir.import.add');
    }
    return;
  }
  let frame = name ? frames.find((f) => f.alias === name) : frames.length === 1 ? frames[0] : undefined;
  if (!frame) {
    frame = (
      await vscode.window.showQuickPick(
        frames.map((f) => {
          const s = configured.find((c) => c.name === f.alias);
          const desc = !s ? vscode.l10n.t('not configured') : s.kind === 'doors' ? `DOORS ${s.dataserver ?? `data/${f.input}`}` : `${s.url} – ${s.jql}`;
          return { label: f.alias, description: desc, detail: vscode.workspace.asRelativePath(f.dir), frame: f };
        }),
        { placeHolder: vscode.l10n.t('Choose an import') },
      )
    )?.frame;
  }
  if (!frame) return;
  const chosen = frame;
  return { frame: chosen, src: configured.find((c) => c.name === chosen.alias) };
}

/** Runs an import (IMP-001) and shows the result read only (IMP-004). */
async function importNow(context: vscode.ExtensionContext, name?: string): Promise<void> {
  if (!client) return;
  const picked = await pickImport(name);
  if (!picked) return;
  const { frame, src } = picked;
  if (!src) {
    const open = vscode.l10n.t('Open settings');
    const msg = vscode.l10n.t('Import {0} has no connection in the settings (visualdocdir.import.sources) – server, query and user are configured per user.', frame.alias);
    if ((await vscode.window.showErrorMessage(msg, open)) === open) {
      await vscode.commands.executeCommand('workbench.action.openSettings', 'visualdocdir.import.sources');
    }
    return;
  }
  importLog ??= vscode.window.createOutputChannel('VisualDocDir Import');
  const log = importLog;
  const result = await runImport(context, src, frame, log);
  if (result.status === 'not-started') {
    if (result.message) void vscode.window.showErrorMessage(result.message);
    return;
  }
  if (result.status === 'cancelled') return;
  if (result.status === 'failed') {
    const show = vscode.l10n.t('Show log');
    const creds = vscode.l10n.t('Set credentials');
    const failed = src.kind === 'doors' ? vscode.l10n.t('DOORS import {0} failed.', src.name) : vscode.l10n.t('Jira import {0} failed.', src.name);
    const pick = await vscode.window.showErrorMessage(failed + (result.message ? ` ${result.message}` : ''), show, creds);
    if (pick === show) log.show();
    if (pick === creds) await askSecrets(context, src);
    return;
  }
  await client.sendNotification('vdd/reload');
  const open = vscode.l10n.t('Show issues');
  const ownBranch = frame.storage === 'branch' && !(src.kind === 'doors' && !gathersDoors(src));
  const hint = ownBranch ? ' ' + vscode.l10n.t('Push the branch data/{0} so that others and the CI build get the data.', frame.input) : '';
  const done =
    src.kind === 'doors'
      ? vscode.l10n.t('{0} DOORS objects imported into {1} ({2}).', result.count ?? 0, frame.alias, result.message ?? '')
      : vscode.l10n.t('{0} issues imported into {1} ({2}).', result.count ?? 0, frame.alias, result.message ?? '');
  const pick = await vscode.window.showInformationMessage(done + hint, open);
  if (pick === open && frame.root) {
    const workdir = path.join(frame.root, '.vdd', 'import', frame.alias, 'workdir');
    const project = fs.readdirSync(workdir, { withFileTypes: true }).find((e) => e.isDirectory() && fs.existsSync(path.join(workdir, e.name, 'name.txt')));
    await EditorPanel.open(context, client, vscode.Uri.file(project ? path.join(workdir, project.name) : workdir));
  }
}

async function setImportCredentials(context: vscode.ExtensionContext): Promise<void> {
  const pick = await vscode.window.showQuickPick(
    sources().map((s) => ({ label: s.name, description: s.kind === 'doors' ? `DOORS ${s.dataserver ?? ''}` : `${s.url} (${s.auth})`, src: s })),
    { placeHolder: vscode.l10n.t('Credentials of which import?') },
  );
  if (!pick) return;
  if (await askSecrets(context, pick.src)) void vscode.window.showInformationMessage(vscode.l10n.t('Credentials of {0} stored in the secret store.', pick.src.name));
}

async function forgetImportCredentials(context: vscode.ExtensionContext): Promise<void> {
  const pick = await vscode.window.showQuickPick(
    sources().map((s) => ({ label: s.name, description: s.url ?? s.dataserver ?? '' })),
    { placeHolder: vscode.l10n.t('Delete the stored credentials of which import?') },
  );
  if (!pick) return;
  await forgetSecrets(context, pick.label);
  void vscode.window.showInformationMessage(vscode.l10n.t('Credentials of {0} deleted.', pick.label));
}

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  context.subscriptions.push(
    vscode.commands.registerCommand('visualdocdir.openEditor', (uri?: vscode.Uri) => openEditor(context, uri)),
    vscode.commands.registerCommand('visualdocdir.newDocument', (uri?: vscode.Uri) => newDocument(context, uri)),
    vscode.commands.registerCommand('visualdocdir.newCollection', () => newCollection(context)),
    // Context menus pass (uri, selectedUris); only a known stage name is a format.
    vscode.commands.registerCommand('visualdocdir.build', (uri?: unknown, stage?: unknown) =>
      buildDocument(
        uri instanceof vscode.Uri ? uri : undefined,
        typeof stage === 'string' && formats().some((f) => f.stage === stage) ? stage : undefined,
      ),
    ),
    vscode.commands.registerCommand('visualdocdir.showBuildLog', () => buildLog?.show()),
    vscode.commands.registerCommand('visualdocdir.openBuildResult', (file: string) => openResult(file)),
    vscode.commands.registerCommand('visualdocdir.showHtml', (file: string) => showHtmlFile(file)),
    vscode.commands.registerCommand('visualdocdir.renameFragment', (from: string, to: string) => renameFragment(from, to)),
    vscode.commands.registerCommand('visualdocdir.import.add', () => addImport(context)),
    vscode.commands.registerCommand('visualdocdir.import.run', (name?: unknown) => importNow(context, typeof name === 'string' ? name : undefined)),
    vscode.commands.registerCommand('visualdocdir.import.setCredentials', () => setImportCredentials(context)),
    vscode.commands.registerCommand('visualdocdir.import.forgetCredentials', () => forgetImportCredentials(context)),
    vscode.commands.registerCommand('visualdocdir.import.showLog', () => importLog?.show()),
    vscode.commands.registerCommand('visualdocdir.restartServer', async () => {
      await client?.stop();
      await start(context);
    }),
    vscode.commands.registerCommand('visualdocdir.firewall', () => firewall(context)),
    vscode.workspace.onDidChangeConfiguration(async (e) => {
      // Another DocDir draws other formats: check again (CHK-005). Builds read their settings themselves.
      if (e.affectsConfiguration('visualdocdir.build')) {
        await client?.sendNotification('vdd/docdirSettings', docdirSettings());
        EditorPanel.refreshAll();
      }
      // Build and editor settings (shortcuts) and the link search need no restart of the language server.
      const local = ['visualdocdir.build', 'visualdocdir.editor', 'visualdocdir.code.linkSearch', 'visualdocdir.code.linkRelation'];
      if (e.affectsConfiguration('visualdocdir') && !local.some((k) => e.affectsConfiguration(k))) {
        await client?.stop();
        await start(context);
      }
    }),
  );
  // Link search in source code comments (TRC-006).
  registerCodeLinkSearch(context, () => client);
  try {
    await start(context);
  } catch (e) {
    void vscode.window.showErrorMessage(`VisualDocDir: language server could not be started: ${e}`);
  }
}

export async function deactivate(): Promise<void> {
  await client?.stop();
}
