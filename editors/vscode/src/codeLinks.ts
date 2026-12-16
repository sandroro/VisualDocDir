// Link search in source code comments (TRC-006): typing `dd:` in a comment
// (or the command "Insert DocDir Link") opens a quick pick over all
// fragments; the choice becomes `dd:urn:uuid:…?rel=implement`. The targets
// come from the language server's completion, which also decides whether the
// cursor is in a comment. Each entry shows kind and text; the active one is
// previewed beside the editor. The suggest widget stays out of it.
// dd:urn:uuid:45809673-dc72-43b6-a0ba-791033bf8438?rel=implement

import * as path from 'path';
import * as vscode from 'vscode';
import type { LanguageClient } from 'vscode-languageclient/node';

import { endsWithLinkStart, itemDetail, linkStartFor, linkText, validRel } from './codelinklib';

interface LspRange {
  start: { line: number; character: number };
  end: { line: number; character: number };
}
interface LspItem {
  label: string;
  detail?: string;
  documentation?: string | { value: string };
  textEdit?: { range?: LspRange; newText: string };
  /** `file`: URI of the target's content file (vdd-lsp). */
  data?: { file?: unknown };
}
interface Pick extends vscode.QuickPickItem {
  item: LspItem;
}

let codeExtensions = new Set<string>();
let busy = false;

/** File extensions of source files with links in comments (empty: off). */
export function setCodeExtensions(exts: string[], enabled: boolean): void {
  codeExtensions = new Set(enabled ? exts.map((e) => e.toLowerCase()) : []);
}

function isCodeFile(doc: vscode.TextDocument): boolean {
  return doc.uri.scheme === 'file' && codeExtensions.has(path.extname(doc.fileName).slice(1).toLowerCase());
}

function settings(): { auto: boolean; rel: string; preview: boolean } {
  const c = vscode.workspace.getConfiguration('visualdocdir.code');
  const rel = c.get<string>('linkRelation', 'implement') ?? 'implement';
  return {
    auto: c.get<boolean>('linkSearch', true) !== false,
    rel: validRel(rel) ? rel : 'implement',
    preview: c.get<boolean>('linkPreview', true) !== false,
  };
}

/**
 * Whether the suggest widget must not show the server's link targets in
 * `doc`: in source code the search replaces it (unless `linkSearch` is off).
 */
export function hidesLinkCompletion(doc: vscode.TextDocument): boolean {
  return isCodeFile(doc) && settings().auto;
}

/** Tabs showing `uri`. */
function tabsOf(uri: vscode.Uri): vscode.Tab[] {
  const key = uri.toString();
  return vscode.window.tabGroups.all
    .flatMap((g) => g.tabs)
    .filter((t) => t.input instanceof vscode.TabInputText && t.input.uri.toString() === key);
}

/** Preview of the active link target beside the editor, closed again at the end. */
class Preview {
  private opened = new Map<string, vscode.Uri>();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private done = false;

  show(item: LspItem | undefined): void {
    if (this.timer) clearTimeout(this.timer);
    const file = item?.data?.file;
    if (typeof file !== 'string' || !file.startsWith('file:')) return;
    this.timer = setTimeout(() => void this.open(vscode.Uri.parse(file)), 100);
  }

  private async open(uri: vscode.Uri): Promise<void> {
    if (this.done) return;
    const key = uri.toString();
    if (!this.opened.has(key) && tabsOf(uri).length) return; // open anyway, leave it alone
    this.opened.set(key, uri);
    try {
      await vscode.commands.executeCommand('vscode.open', uri, { viewColumn: vscode.ViewColumn.Beside, preview: true, preserveFocus: true });
    } catch {
      // no preview for this target
    }
    if (this.done) await this.close();
  }

  /** Closes the previews (unless edited meanwhile). */
  async close(): Promise<void> {
    this.done = true;
    if (this.timer) clearTimeout(this.timer);
    const tabs = [...this.opened.values()].flatMap(tabsOf).filter((t) => !t.isDirty);
    this.opened.clear();
    if (tabs.length) await vscode.window.tabGroups.close(tabs, true);
  }
}

/** Quick pick over the link targets; with `preview`, the active one is shown beside the editor. */
async function pickTarget(items: LspItem[], preview: boolean): Promise<LspItem | undefined> {
  const qp = vscode.window.createQuickPick<Pick>();
  qp.placeholder = vscode.l10n.t('Search the fragment to link: name, path or ID');
  qp.matchOnDescription = true;
  // The preview editor must not close the search.
  qp.ignoreFocusOut = preview;
  qp.items = items.map((item) => {
    const doc = typeof item.documentation === 'string' ? item.documentation : item.documentation?.value ?? '';
    return { label: item.label, description: item.detail, detail: itemDetail(doc) || undefined, item };
  });
  const view = preview ? new Preview() : undefined;
  const picked = await new Promise<LspItem | undefined>((resolve) => {
    let choice: LspItem | undefined;
    qp.onDidChangeActive((active) => view?.show(active[0]?.item));
    qp.onDidAccept(() => {
      choice = qp.selectedItems[0]?.item ?? qp.activeItems[0]?.item;
      qp.hide();
    });
    qp.onDidHide(() => resolve(choice));
    qp.show();
  });
  qp.dispose();
  await view?.close();
  return picked;
}

/** Searches a link target and inserts the link at the cursor of `editor`. */
async function search(client: LanguageClient | undefined, editor: vscode.TextEditor, auto: boolean, at?: vscode.Position): Promise<void> {
  const doc = editor.document;
  if (!client || !isCodeFile(doc)) {
    if (!auto) void vscode.window.showInformationMessage(vscode.l10n.t('DocDir links can only be inserted in comments of source code.'));
    return;
  }
  let pos = at ?? editor.selection.active;
  // Add `dd:` unless it is already before the cursor.
  let added: vscode.Range | undefined;
  const before = doc.lineAt(pos.line).text.slice(0, pos.character);
  if (!endsWithLinkStart(before)) {
    const start = linkStartFor(before);
    if (!(await editor.edit((b) => b.insert(pos, start), { undoStopBefore: true, undoStopAfter: false }))) return;
    added = new vscode.Range(pos, pos.translate(0, start.length));
    pos = added.end;
  }
  const removeAdded = async (): Promise<void> => {
    if (added) await editor.edit((b) => b.delete(added!), { undoStopBefore: false, undoStopAfter: true });
  };
  const version = doc.version;
  let result: LspItem[] | { items: LspItem[] } | null = null;
  try {
    result = await client.sendRequest('textDocument/completion', {
      textDocument: { uri: client.code2ProtocolConverter.asUri(doc.uri) },
      position: { line: pos.line, character: pos.character },
    });
  } catch {
    result = null;
  }
  if (doc.version !== version) return; // typed on meanwhile
  const { rel } = settings();
  const items = (Array.isArray(result) ? result : result?.items ?? []).filter(
    (i) => i.textEdit?.range && linkText(i.textEdit.newText, rel) !== null,
  );
  if (!items.length) {
    await removeAdded();
    if (!auto) void vscode.window.showInformationMessage(vscode.l10n.t('DocDir links can only be inserted in comments of source code.'));
    return;
  }
  // Other providers' suggest widget opened by `:` would compete with the quick pick.
  await vscode.commands.executeCommand('hideSuggestWidget');
  const pick = await pickTarget(items, settings().preview);
  if (!pick || doc.isClosed || doc.version !== version) {
    if (!pick && !auto) await removeAdded();
    return;
  }
  // Back to the source after the preview.
  if (vscode.window.activeTextEditor?.document !== doc) {
    editor = await vscode.window.showTextDocument(doc, { viewColumn: editor.viewColumn, preserveFocus: false });
  }
  const edit = pick.textEdit!;
  const range = client.protocol2CodeConverter.asRange(edit.range!);
  const text = linkText(edit.newText, rel)!;
  if (!(await editor.edit((b) => b.replace(range, text), { undoStopBefore: !added, undoStopAfter: true }))) return;
  const end = range.start.translate(0, text.length);
  editor.selection = new vscode.Selection(end, end);
}

/** Registers the command and the trigger on typed `dd:`. */
export function registerCodeLinkSearch(context: vscode.ExtensionContext, client: () => LanguageClient | undefined): void {
  const run = async (editor: vscode.TextEditor, auto: boolean, at?: vscode.Position): Promise<void> => {
    if (busy) return;
    busy = true;
    try {
      await search(client(), editor, auto, at);
    } finally {
      busy = false;
    }
  };
  context.subscriptions.push(
    vscode.commands.registerTextEditorCommand('visualdocdir.insertCodeLink', (editor) => run(editor, false)),
    vscode.workspace.onDidChangeTextDocument((e) => {
      const editor = vscode.window.activeTextEditor;
      if (!editor || e.document !== editor.document || e.reason !== undefined || e.contentChanges.length !== 1) return;
      const change = e.contentChanges[0];
      if (change.text !== ':' || change.rangeLength !== 0 || editor.selections.length !== 1) return;
      if (!settings().auto || !isCodeFile(e.document)) return;
      const at = change.range.start.translate(0, 1);
      if (!endsWithLinkStart(e.document.lineAt(at.line).text.slice(0, at.character))) return;
      void run(editor, true, at);
    }),
  );
}
