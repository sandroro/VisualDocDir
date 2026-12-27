// Webview panel hosting the visual editor for one DocDir article.

import * as fs from 'fs';
import * as path from 'path';
import * as vscode from 'vscode';
import { LanguageClient } from 'vscode-languageclient/node';

import { DocDirView, htmlBuild } from './docdirView';
import { fragmentStatus, history } from './git';
import { executePlan, Plan, snapshot, undo, Undo } from './plan';
import * as proc from './proc';

/** Language server requests the editor may call (structure operations). */
const RPC_METHODS = new Set([
  'vdd/planRestyle',
  'vdd/planRegisterDocument',
  'vdd/planWidened',
  'vdd/traceGraph',
  'vdd/traceMatrix',
  'vdd/traceCoverage',
  'vdd/traceImpact',
  'vdd/traceFacets',
  'vdd/planConfirmRelation',
  'vdd/tracePlantuml',
  'vdd/planGraphDiagram',
  'vdd/planAddRelation',
  'vdd/planEditRelation',
  'vdd/traceDiff',
  'vdd/docDiff',
  'vdd/gitRefs',
  'vdd/diffObject',
  'vdd/planInsert',
  'vdd/planMove',
  'vdd/planWidenIds',
  'vdd/deleteImpact',
  'vdd/planDelete',
  'vdd/searchFragments',
  'vdd/planCopy',
  'vdd/planSplit',
  'vdd/mergeImpact',
  'vdd/planMerge',
  'vdd/metaForm',
  'vdd/planMeta',
  'vdd/planAnnotation',
  'vdd/planRelations',
  'vdd/planRepairText',
  'vdd/planSuggestion',
  'vdd/problems',
  'vdd/planSplitTable',
  'vdd/planJoinTable',
  'vdd/planSplitList',
  'vdd/planJoinList',
  'vdd/planSaveTemplate',
  'vdd/newFragmentForm',
  'vdd/planSaveType',
  'vdd/swapImpact',
  'vdd/planSwapIds',
  'vdd/promoteInfo',
  'vdd/planPromote',
  'vdd/planDeclareSchema',
  'vdd/relationTypes',
  'vdd/lineageOf',
]);

/** Requests that only read the index; no reload needed before them. */
const READ_ONLY = new Set(['vdd/searchFragments', 'vdd/relationTypes', 'vdd/lineageOf', 'vdd/traceFacets', 'vdd/planWidened', 'vdd/metaForm', 'vdd/gitRefs', 'vdd/diffObject']);

interface DocFragment {
  urn: string | null;
  dir: string;
  objectPath: string | null;
  objectUri?: string;
  imported?: boolean;
}

interface DocumentModel {
  dir: string;
  alias: string;
  name: string;
  fragments: DocFragment[];
}

type EditorMessage =
  | { type: 'ready' }
  | { type: 'save'; dir: string; file: string; text: string }
  | { type: 'openFile'; dir: string; file: string; line?: number }
  | { type: 'openUrn'; urn: string }
  | { type: 'openFragment'; dir: string }
  | { type: 'rpc'; id: number; method: string; params: unknown }
  | { type: 'execute'; id: number; plan: Plan }
  | { type: 'pickImage'; id: number; extensions: string[] }
  | { type: 'undo'; id: number }
  | { type: 'history'; id: number; dir: string }
  | { type: 'saveHtml'; id: number; name: string; html: string }
  | { type: 'build'; stage: string }
  | { type: 'showDocDir'; urn: string | null }
  | { type: 'openOrigin'; url: string }
  | { type: 'customizeKeys' }
  | { type: 'layout'; layout: unknown }
  | { type: 'compareView'; view: unknown };

/** Layout of the areas around the text, per user for all documents (EDT-024). */
const LAYOUT_KEY = 'visualdocdir.editor.layout';

/** Display of the comparison between Git states, per user (COL-004). */
const COMPARE_KEY = 'visualdocdir.editor.compare';

/** Own shortcuts of the visual editor: action id → key (EDT-019). */
function keybindings(): Record<string, string> {
  return vscode.workspace.getConfiguration('visualdocdir.editor').get<Record<string, string>>('keybindings', {});
}

export class EditorPanel {
  private static panels = new Map<string, EditorPanel>();

  private readonly panel: vscode.WebviewPanel;
  private readonly disposables: vscode.Disposable[] = [];
  /** Files written by the editor itself, with time, to ignore their watcher events. */
  private readonly ownWrites = new Map<string, number>();
  private refreshTimer: NodeJS.Timeout | undefined;
  /** Text edits still being written; requests wait for them. */
  private saving: Promise<unknown> = Promise.resolve();
  /** Until this time, file events are caused by an executed plan. */
  private quietUntil = 0;
  /** Executed structure operations, most recent last (EDT-013). */
  private readonly undoStack: Undo[] = [];
  /** Fragment to show once the editor has loaded. */
  private pendingFocus: string | undefined;

  /** Tells the editors of a document about a running or finished build. */
  static notifyBuild(dir: string, state: 'running' | 'finished' | 'failed' | 'cancelled', what: string): void {
    void EditorPanel.panels.get(dir)?.panel.webview.postMessage({ type: 'buildState', state, what });
  }

  /** Reads the documents of all editors again. */
  static refreshAll(): void {
    for (const p of EditorPanel.panels.values()) p.scheduleRefresh();
  }

  /** Build messages by fragment URN, shown at the elements (CHK-002). */
  static buildMessages(dir: string, items: { urn?: string; message: string; severity: string }[]): void {
    const byUrn: Record<string, { message: string; severity: string }[]> = {};
    for (const d of items) if (d.urn) (byUrn[d.urn] ??= []).push({ message: d.message, severity: d.severity });
    void EditorPanel.panels.get(dir)?.panel.webview.postMessage({ type: 'buildMessages', messages: byUrn });
  }

  /** After a build: rendered objects for the editor, fresh DocDir view. */
  static buildFinished(dir: string): void {
    const p = EditorPanel.panels.get(dir);
    if (!p) return;
    p.sendBuildOutput();
    const b = htmlBuild(p.model.dir, p.model.alias);
    if (b) DocDirView.refresh(p.model.alias, b);
  }

  /** URNs of objects whose file changed after `time`, also outside of the editor. */
  private changedSince(time: Date | undefined): string[] {
    if (!time) return [];
    return this.model.fragments.flatMap((f) => {
      if (!f.urn || !f.objectPath) return [];
      try {
        return fs.statSync(f.objectPath).mtime > time ? [f.urn] : [];
      } catch {
        return [];
      }
    });
  }

  /** Rendered objects of the last HTML build by URN (EDT-008). */
  private sendBuildOutput(): void {
    const b = htmlBuild(this.model.dir, this.model.alias);
    const objects: Record<string, string> = {};
    for (const [urn, file] of Object.entries(b?.objects ?? {})) objects[urn] = this.panel.webview.asWebviewUri(vscode.Uri.file(file)).toString();
    void this.panel.webview.postMessage({ type: 'buildOutput', available: !!b, time: b?.time.toISOString() ?? null, objects, outdated: this.changedSince(b?.time) });
  }

  /** Opens (or reveals) the editor for the article containing `uri`;
   *  `focus` is a fragment directory to scroll to. */
  static async open(context: vscode.ExtensionContext, client: LanguageClient, uri: vscode.Uri, focus?: string): Promise<void> {
    const model = await client.sendRequest<DocumentModel | null>('vdd/document', { uri: uri.toString() });
    if (!model) {
      void vscode.window.showWarningMessage(
        vscode.l10n.t('No DocDir document found for {0}', vscode.workspace.asRelativePath(uri)),
      );
      return;
    }
    const existing = EditorPanel.panels.get(model.dir);
    if (existing) {
      existing.panel.reveal();
      if (focus) await existing.panel.webview.postMessage({ type: 'focus', dir: focus });
      return;
    }
    const panel = new EditorPanel(context, client, model);
    panel.pendingFocus = focus;
    EditorPanel.panels.set(model.dir, panel);
  }

  private constructor(
    private readonly context: vscode.ExtensionContext,
    private readonly client: LanguageClient,
    private model: DocumentModel,
  ) {
    const media = vscode.Uri.joinPath(context.extensionUri, 'media');
    const roots = [media, vscode.Uri.file(model.dir), ...(vscode.workspace.workspaceFolders ?? []).map((f) => f.uri)];
    this.panel = vscode.window.createWebviewPanel('visualdocdir.editor', model.name, vscode.ViewColumn.Active, {
      enableScripts: true,
      retainContextWhenHidden: true,
      localResourceRoots: roots,
    });
    this.panel.iconPath = vscode.Uri.joinPath(context.extensionUri, 'images', 'icon.png');
    this.panel.webview.html = this.html(media);

    this.panel.webview.onDidReceiveMessage((m: EditorMessage) => this.onMessage(m), null, this.disposables);
    this.panel.onDidDispose(() => this.dispose(), null, this.disposables);
    this.panel.onDidChangeViewState(
      (e) => {
        if (!e.webviewPanel.visible) void this.panel.webview.postMessage({ type: 'flush' });
      },
      null,
      this.disposables,
    );

    // Changes on disk (other editors, Git) update the visual editor.
    const watcher = vscode.workspace.createFileSystemWatcher(new vscode.RelativePattern(vscode.Uri.file(model.dir), '**/*'));
    const changed = (u: vscode.Uri) => this.onDiskChange(u);
    watcher.onDidChange(changed, null, this.disposables);
    watcher.onDidCreate(changed, null, this.disposables);
    watcher.onDidDelete(changed, null, this.disposables);
    this.disposables.push(watcher);
    // The DocDir of the collection decides which diagrams are possible (CHK-005),
    // the configuration which suggestions are shown (CHK-007). For a folder
    // that appears together with its files, only the folder is reported.
    const lock = vscode.workspace.createFileSystemWatcher('**/{flake.lock,docdir.toml,.vdd,.vdd/config.json}');
    lock.onDidChange(() => this.scheduleRefresh(), null, this.disposables);
    lock.onDidCreate(() => this.scheduleRefresh(), null, this.disposables);
    lock.onDidDelete(() => this.scheduleRefresh(), null, this.disposables);
    this.disposables.push(lock);
    // For a file that is also open as text, the language server knows the new
    // content only once VS Code has reloaded the tab – after the refresh above.
    this.disposables.push(
      vscode.workspace.onDidChangeTextDocument((e) => {
        const inside = normalize(e.document.uri.fsPath).startsWith(normalize(this.model.dir + path.sep));
        if (e.contentChanges.length && !e.document.isDirty && e.document.uri.scheme === 'file' && inside && !this.isOwnWrite(e.document.uri)) this.scheduleRefresh();
      }),
    );
    // Own shortcuts of the visual editor (EDT-019) apply at once.
    this.disposables.push(
      vscode.workspace.onDidChangeConfiguration((e) => {
        if (e.affectsConfiguration('visualdocdir.editor.keybindings')) void this.panel.webview.postMessage({ type: 'keybindings', map: keybindings() });
      }),
    );
  }

  private html(media: vscode.Uri): string {
    const w = this.panel.webview;
    const nonce = Array.from({ length: 32 }, () => Math.floor(Math.random() * 36).toString(36)).join('');
    const script = w.asWebviewUri(vscode.Uri.joinPath(media, 'editor.js'));
    const style = w.asWebviewUri(vscode.Uri.joinPath(media, 'editor.css'));
    return `<!DOCTYPE html>
<html lang="${vscode.env.language}">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src ${w.cspSource} data:; connect-src ${w.cspSource}; style-src ${w.cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}';">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<link rel="stylesheet" href="${style}">
</head>
<body>
<div id="header"></div>
<div id="editor"></div>
<script nonce="${nonce}" src="${script}"></script>
</body>
</html>`;
  }

  /** Adds webview URIs for images so the editor can display them. */
  private withUris(model: DocumentModel): DocumentModel {
    for (const f of model.fragments) {
      if (f.objectPath) f.objectUri = this.panel.webview.asWebviewUri(vscode.Uri.file(f.objectPath)).toString();
    }
    return model;
  }

  private async onMessage(m: EditorMessage): Promise<void> {
    switch (m.type) {
      case 'ready':
        await this.panel.webview.postMessage({ type: 'load', model: this.withUris(this.model), lang: vscode.env.language, keybindings: keybindings(), layout: this.context.globalState.get(LAYOUT_KEY), compare: this.context.globalState.get(COMPARE_KEY) });
        if (this.pendingFocus) await this.panel.webview.postMessage({ type: 'focus', dir: this.pendingFocus });
        this.pendingFocus = undefined;
        this.scheduleGitStatus(0);
        this.sendBuildOutput();
        break;
      case 'save': {
        const file = path.join(m.dir, m.file);
        this.ownWrites.set(normalize(file), Date.now());
        // DocDir runs on Linux: always UTF-8 with LF line endings (NFR-004).
        const written = vscode.workspace.fs.writeFile(vscode.Uri.file(file), Buffer.from(m.text.replace(/\r\n/g, '\n'), 'utf8'));
        this.saving = Promise.allSettled([this.saving, written]);
        await written;
        this.scheduleGitStatus();
        break;
      }
      case 'openFile': {
        const pos = new vscode.Position(m.line ?? 0, 0);
        await vscode.window.showTextDocument(vscode.Uri.file(path.join(m.dir, m.file)), {
          viewColumn: vscode.ViewColumn.Beside,
          selection: new vscode.Range(pos, pos),
        });
        break;
      }
      case 'rpc':
        await this.rpc(m.id, async () => {
          if (!RPC_METHODS.has(m.method)) throw new Error(`unknown method ${m.method}`);
          // Plans must be computed on the current files.
          await this.saving;
          if (!READ_ONLY.has(m.method)) await this.client.sendNotification('vdd/reload');
          return this.client.sendRequest(m.method, m.params);
        });
        break;
      case 'execute':
        await this.rpc(m.id, async () => {
          // Imported content is replaced by the next import (IMP-004).
          if (this.model.fragments[0]?.imported) throw new Error(vscode.l10n.t('Imported content is read only; it is replaced by the next import.'));
          this.quietUntil = Date.now() + 3000;
          // Atomic (NFR-002): check against the disk, roll back on errors.
          await this.client.sendRequest('vdd/checkPlan', m.plan);
          const before = await snapshot(m.plan);
          await executePlan(m.plan, before);
          this.undoStack.push(before);
          if (this.undoStack.length > 50) this.undoStack.shift();
          await this.client.sendNotification('vdd/reload');
          await this.refresh(m.plan.focus ?? undefined);
          return true;
        });
        break;
      case 'undo':
        await this.rpc(m.id, async () => {
          const last = this.undoStack.pop();
          if (!last) return false;
          this.quietUntil = Date.now() + 3000;
          await undo(last);
          await this.client.sendNotification('vdd/reload');
          await this.refresh();
          return true;
        });
        break;
      case 'pickImage':
        await this.rpc(m.id, async () => {
          const picked = await vscode.window.showOpenDialog({
            canSelectMany: false,
            filters: { [vscode.l10n.t('Images')]: m.extensions },
          });
          if (!picked?.[0]) return null;
          const data = await vscode.workspace.fs.readFile(picked[0]);
          return { name: path.basename(picked[0].fsPath), ext: path.extname(picked[0].fsPath).slice(1), data: Buffer.from(data).toString('base64') };
        });
        break;
      case 'history':
        await this.rpc(m.id, () => history(m.dir));
        break;
      case 'saveHtml':
        await this.rpc(m.id, async () => {
          const target = await vscode.window.showSaveDialog({
            defaultUri: vscode.Uri.file(path.join(path.dirname(this.model.dir), m.name)),
            filters: { HTML: ['html'] },
          });
          if (!target) return false;
          await vscode.workspace.fs.writeFile(target, Buffer.from(m.html, 'utf8'));
          return true;
        });
        break;
      case 'build':
        // Pending text edits are saved before the working tree is copied.
        await this.panel.webview.postMessage({ type: 'flush' });
        await new Promise((r) => setTimeout(r, 400));
        void vscode.commands.executeCommand('visualdocdir.build', vscode.Uri.file(this.model.dir), m.stage);
        break;
      case 'showDocDir': {
        // The real DocDir rendering next to the editor (EDT-015).
        const b = htmlBuild(this.model.dir, this.model.alias);
        if (b) {
          DocDirView.show(this.model.alias, b, m.urn ?? undefined);
          break;
        }
        const now = vscode.l10n.t('Build HTML now');
        if ((await vscode.window.showInformationMessage(vscode.l10n.t('There is no HTML build of {0} yet.', this.model.alias), now)) === now) {
          await vscode.commands.executeCommand('visualdocdir.build', vscode.Uri.file(this.model.dir), 'html');
          const built = htmlBuild(this.model.dir, this.model.alias);
          if (built) DocDirView.show(this.model.alias, built, m.urn ?? undefined);
        }
        break;
      }
      case 'openFragment':
        await EditorPanel.open(this.context, this.client, vscode.Uri.file(m.dir), m.dir);
        break;
      case 'layout':
        await this.context.globalState.update(LAYOUT_KEY, m.layout);
        break;
      case 'compareView':
        await this.context.globalState.update(COMPARE_KEY, m.view);
        break;
      case 'customizeKeys':
        await vscode.commands.executeCommand('workbench.action.openSettings', 'visualdocdir.editor.keybindings');
        break;
      case 'openOrigin':
        // Source of imported content: Jira issue (web) or DOORS object (doors://, DOORS client), IMP-004.
        if (/^(https?|doors):\/\//i.test(m.url)) await proc.openExternal(vscode.Uri.parse(m.url));
        break;
      case 'openUrn': {
        const symbols = await vscode.commands.executeCommand<vscode.SymbolInformation[]>('vscode.executeWorkspaceSymbolProvider', m.urn);
        const target = symbols?.[0];
        if (target) await vscode.window.showTextDocument(target.location.uri, { viewColumn: vscode.ViewColumn.Beside });
        else void vscode.window.showWarningMessage(vscode.l10n.t('Link target {0} not found', m.urn));
        break;
      }
    }
  }

  /** Answers a request of the editor with its result or error message. */
  private async rpc(id: number, fn: () => Promise<unknown>): Promise<void> {
    try {
      const result = await fn();
      await this.panel.webview.postMessage({ type: 'response', id, result });
    } catch (e) {
      const error = e instanceof Error ? e.message : String(e);
      await this.panel.webview.postMessage({ type: 'response', id, error });
    }
  }

  private onDiskChange(uri: vscode.Uri): void {
    if (Date.now() < this.quietUntil) return;
    if (!this.isOwnWrite(uri)) this.scheduleRefresh();
  }

  /** Whether the visual editor itself has just saved the file. */
  private isOwnWrite(uri: vscode.Uri): boolean {
    const own = this.ownWrites.get(normalize(uri.fsPath));
    return !!own && Date.now() - own < 2000;
  }

  private scheduleRefresh(): void {
    clearTimeout(this.refreshTimer);
    this.refreshTimer = setTimeout(() => void this.refresh(), 400);
  }

  /** Reloads the model; the language server re-reads changed files itself. */
  private async refresh(focus?: string): Promise<void> {
    const model = await this.client.sendRequest<DocumentModel | null>('vdd/document', { uri: vscode.Uri.file(this.model.dir).toString() });
    if (!model) return;
    this.model = model;
    await this.panel.webview.postMessage({ type: 'update', model: this.withUris(model), focus });
    this.scheduleGitStatus(0);
  }

  private gitTimer: NodeJS.Timeout | undefined;

  /** Sends the Git state of the fragments (COL-002), debounced. */
  private scheduleGitStatus(delay = 1500): void {
    clearTimeout(this.gitTimer);
    this.gitTimer = setTimeout(async () => {
      const status = await fragmentStatus(this.model.dir, this.model.fragments.map((f) => f.dir));
      await this.panel.webview.postMessage({ type: 'gitStatus', status });
    }, delay);
  }

  private dispose(): void {
    EditorPanel.panels.delete(this.model.dir);
    clearTimeout(this.refreshTimer);
    clearTimeout(this.gitTimer);
    this.disposables.forEach((d) => d.dispose());
  }
}

function normalize(p: string): string {
  const n = path.normalize(p);
  return process.platform === 'win32' ? n.toLowerCase() : n;
}
