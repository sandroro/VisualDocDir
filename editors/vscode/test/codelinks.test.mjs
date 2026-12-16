// Link search in source code comments (TRC-006): pure helpers and the flow
// of codeLinks.ts against a stubbed `vscode` and a fake language client that
// answers like vdd-lsp (completion only in comments).
// Run: npm test (compiles src to out first).
// dd:urn:uuid:45809673-dc72-43b6-a0ba-791033bf8438?rel=verify
import assert from 'node:assert/strict';
import Module from 'node:module';
import { test } from 'node:test';

import lib from '../out/codelinklib.js';

test('link start before the cursor', () => {
  assert.equal(lib.endsWithLinkStart('// dd:'), true);
  assert.equal(lib.endsWithLinkStart('dd:'), true);
  assert.equal(lib.endsWithLinkStart('/* (dd:'), true);
  assert.equal(lib.endsWithLinkStart('// odd:'), false);
  assert.equal(lib.endsWithLinkStart('// dd'), false);
  assert.equal(lib.linkStartFor('// '), 'dd:');
  assert.equal(lib.linkStartFor('// x'), ' dd:');
  assert.equal(lib.linkStartFor(''), 'dd:');
});

test('link text from the completion snippet', () => {
  const urn = 'urn:uuid:0d3a6c1e-1111-4a8e-9a0b-000000000001';
  assert.equal(lib.linkText(`dd:${urn}?rel=\${1:implement}`, 'implement'), `dd:${urn}?rel=implement`);
  assert.equal(lib.linkText(`dd:${urn}?rel=\${1:implement}`, 'verify'), `dd:${urn}?rel=verify`);
  assert.equal(lib.linkText(`dd:${urn}?rel=\${1:implement}`, ''), `dd:${urn}`);
  assert.equal(lib.linkText('docdir:Doc/A', 'implement'), null);
  assert.equal(lib.validRel('implement'), true);
  assert.equal(lib.validRel('a b'), false);
});

test('detail line from the target description', () => {
  const doc = '**Doc › Notbremsung**\n\nAnforderung · `Doc/REQ-001` · 2 eingehende Links\n\n> Das System muss \\_sofort\\_ bremsen.\n\n`urn:uuid:x`';
  assert.equal(lib.itemDetail(doc), 'Anforderung · Das System muss _sofort_ bremsen.');
  assert.equal(lib.itemDetail('**A**\n\nAbschnitt · `Doc/A`'), 'Abschnitt');
  assert.equal(lib.itemDetail(''), '');
});

// ---- stubbed vscode ----------------------------------------------------------

class Position {
  constructor(line, character) { this.line = line; this.character = character; }
  translate(dl, dc) { return new Position(this.line + dl, this.character + dc); }
}
class Range {
  constructor(start, end) { this.start = start; this.end = end; }
}
class Selection extends Range {
  constructor(anchor, active) { super(anchor, active); this.active = active; }
}

class TabInputText {
  constructor(uri) { this.uri = uri; }
}
const uri = (s) => ({ scheme: 'file', toString: () => s });

const ui = { picks: [], infos: [], answer: undefined, config: {}, opened: [], tabs: [], closed: [] };

// Quick pick that answers with ui.answer(items) once shown: highlights the
// item (preview), then accepts it; no answer hides the pick (Escape).
function createQuickPick() {
  const on = {};
  const qp = {
    items: [], activeItems: [], selectedItems: [],
    onDidChangeActive: (f) => { on.active = f; },
    onDidAccept: (f) => { on.accept = f; },
    onDidHide: (f) => { on.hide = f; },
    hide: () => on.hide?.(),
    dispose() {},
    show() {
      ui.picks.push({ items: qp.items, opts: { matchOnDescription: qp.matchOnDescription, ignoreFocusOut: qp.ignoreFocusOut } });
      const choice = ui.answer?.(qp.items);
      setTimeout(() => {
        if (!choice) return qp.hide();
        qp.activeItems = [choice];
        on.active?.([choice]);
        setTimeout(() => {
          qp.selectedItems = [choice];
          on.accept?.();
        }, 150);
      }, 0);
    },
  };
  return qp;
}

const registered = {};
let changeListener;
const vscode = {
  Position, Range, Selection, TabInputText,
  ViewColumn: { Beside: -2 },
  Uri: { parse: uri },
  l10n: { t: (s) => s },
  window: {
    activeTextEditor: undefined,
    createQuickPick,
    showInformationMessage: async (m) => { ui.infos.push(m); },
    showTextDocument: async (doc) => (vscode.window.activeTextEditor = editors.find((e) => e.document === doc)),
    tabGroups: {
      get all() { return [{ tabs: ui.tabs }]; },
      close: async (tabs) => {
        ui.closed.push(...tabs.map((t) => t.input.uri.toString()));
        ui.tabs = ui.tabs.filter((t) => !tabs.includes(t));
      },
    },
  },
  workspace: {
    getConfiguration: () => ({ get: (k, d) => (k in ui.config ? ui.config[k] : d) }),
    onDidChangeTextDocument: (f) => { changeListener = f; return { dispose() {} }; },
  },
  commands: {
    registerTextEditorCommand: (id, f) => { registered[id] = f; return { dispose() {} }; },
    executeCommand: async (id, u, opts) => {
      if (id !== 'vscode.open') return undefined;
      ui.opened.push({ file: u.toString(), opts });
      if (!ui.tabs.some((t) => t.input.uri.toString() === u.toString())) ui.tabs.push({ input: new TabInputText(u), isDirty: false });
    },
  },
};
const load = Module._load;
Module._load = function (request, ...rest) {
  return request === 'vscode' ? vscode : load.call(this, request, ...rest);
};
const { hidesLinkCompletion, registerCodeLinkSearch, setCodeExtensions } = (await import('../out/codeLinks.js')).default;

const URN = 'urn:uuid:0d3a6c1e-1111-4a8e-9a0b-000000000001';

const editors = [];
function makeEditor(file, text) {
  const doc = {
    uri: { scheme: 'file', fsPath: file },
    fileName: file,
    version: 1,
    isClosed: false,
    lines: text.split('\n'),
    lineAt(n) { return { text: this.lines[n] }; },
    getText() { return this.lines.join('\n'); },
  };
  const replace = (range, s) => {
    const l = doc.lines[range.start.line];
    doc.lines[range.start.line] = l.slice(0, range.start.character) + s + l.slice(range.end.character);
    doc.version++;
  };
  const editor = {
    document: doc,
    selections: [null],
    selection: new Selection(new Position(0, 0), new Position(0, 0)),
    async edit(cb) {
      cb({
        insert: (p, s) => replace(new Range(p, p), s),
        delete: (r) => replace(r, ''),
        replace: (r, s) => replace(r, s),
      });
      return true;
    },
  };
  editors.push(editor);
  return editor;
}

// Answers like vdd-lsp: targets only when the `dd:` token is in a `//` comment.
const client = {
  code2ProtocolConverter: { asUri: (u) => `file://${u.fsPath}` },
  protocol2CodeConverter: { asRange: (r) => new Range(new Position(r.start.line, r.start.character), new Position(r.end.line, r.end.character)) },
  doc: undefined,
  async sendRequest(method, params) {
    assert.equal(method, 'textDocument/completion');
    const line = this.doc.lines[params.position.line].slice(0, params.position.character);
    const start = line.lastIndexOf('dd:');
    if (start < 0 || !line.slice(0, start).includes('//')) return null;
    const range = { start: { line: params.position.line, character: start }, end: params.position };
    return {
      isIncomplete: false,
      items: [
        { label: 'Doc › Spurhalten', detail: 'Doc/REQ-002', textEdit: { range, newText: 'dd:urn:uuid:0d3a6c1e-2222-4a8e-9a0b-000000000002?rel=${1:implement}' } },
        {
          label: 'Doc › Notbremsung',
          detail: 'Doc/REQ-001',
          documentation: { kind: 'markdown', value: '**Doc › Notbremsung**\n\nAnforderung · `Doc/REQ-001`\n\n> Das System muss bremsen.' },
          data: { file: 'file:///w/Doc/REQ-001/text.md' },
          textEdit: { range, newText: `dd:${URN}?rel=\${1:implement}` },
        },
      ],
    };
  },
};

const ctx = { subscriptions: [] };
registerCodeLinkSearch(ctx, () => client);
setCodeExtensions(['c', 'rs'], true);
const settle = () => new Promise((r) => setTimeout(r, 400));
const pickNotbremsung = (items) => items.find((i) => i.label.includes('Notbremsung'));

test('typing dd: in a comment opens the search and inserts the link', async () => {
  const editor = makeEditor('/w/src/main.c', 'int x; // dd:');
  vscode.window.activeTextEditor = editor;
  client.doc = editor.document;
  ui.answer = pickNotbremsung;
  changeListener({ document: editor.document, reason: undefined, contentChanges: [{ text: ':', rangeLength: 0, range: new Range(new Position(0, 12), new Position(0, 12)) }] });
  await settle();
  assert.equal(editor.document.lines[0], `int x; // dd:${URN}?rel=implement`);
  assert.equal(ui.picks.at(-1).items.length, 2);
  assert.equal(ui.picks.at(-1).opts.matchOnDescription, true);
  assert.equal(ui.picks.at(-1).items[1].detail, 'Anforderung · Das System muss bremsen.');
  assert.equal(editor.selection.active.character, editor.document.lines[0].length);
  // The highlighted target was previewed beside the editor and closed again.
  assert.deepEqual(ui.opened.at(-1), { file: 'file:///w/Doc/REQ-001/text.md', opts: { viewColumn: -2, preview: true, preserveFocus: true } });
  assert.deepEqual(ui.closed, ['file:///w/Doc/REQ-001/text.md']);
  assert.equal(ui.tabs.length, 0);
});

test('a target already open stays open; linkPreview off shows none', async () => {
  const open = { input: new TabInputText(uri('file:///w/Doc/REQ-001/text.md')), isDirty: false };
  ui.tabs = [open];
  ui.opened = [];
  ui.closed = [];
  ui.answer = pickNotbremsung;
  let editor = makeEditor('/w/src/main.c', '// dd:');
  editor.selection = new Selection(new Position(0, 6), new Position(0, 6));
  vscode.window.activeTextEditor = editor;
  client.doc = editor.document;
  await registered['visualdocdir.insertCodeLink'](editor);
  assert.equal(ui.opened.length, 0);
  assert.deepEqual(ui.tabs, [open]);
  ui.tabs = [];
  ui.config.linkPreview = false;
  editor = makeEditor('/w/src/main.c', '// dd:');
  editor.selection = new Selection(new Position(0, 6), new Position(0, 6));
  vscode.window.activeTextEditor = editor;
  client.doc = editor.document;
  await registered['visualdocdir.insertCodeLink'](editor);
  assert.equal(editor.document.lines[0], `// dd:${URN}?rel=implement`);
  assert.equal(ui.opened.length, 0);
  assert.equal(ui.picks.at(-1).opts.ignoreFocusOut, false);
  delete ui.config.linkPreview;
});

test('the suggest widget offers no link targets in source code while the search is on', () => {
  const doc = (f) => ({ uri: { scheme: 'file' }, fileName: f });
  assert.equal(hidesLinkCompletion(doc('/w/src/main.c')), true);
  assert.equal(hidesLinkCompletion(doc('/w/Doc/text.md')), false);
  ui.config.linkSearch = false;
  assert.equal(hidesLinkCompletion(doc('/w/src/main.c')), false);
  delete ui.config.linkSearch;
});

test('the command adds dd: and removes it again when cancelled', async () => {
  const editor = makeEditor('/w/src/lib.rs', '// siehe');
  client.doc = editor.document;
  editor.selection = new Selection(new Position(0, 8), new Position(0, 8));
  ui.answer = () => undefined;
  await registered['visualdocdir.insertCodeLink'](editor);
  assert.equal(editor.document.lines[0], '// siehe');
  ui.answer = pickNotbremsung;
  ui.config.linkRelation = 'verify';
  await registered['visualdocdir.insertCodeLink'](editor);
  assert.equal(editor.document.lines[0], `// siehe dd:${URN}?rel=verify`);
  delete ui.config.linkRelation;
});

test('outside of comments and in other files nothing is inserted', async () => {
  const n = ui.picks.length;
  const code = makeEditor('/w/src/main.c', 'int x = 1;');
  client.doc = code.document;
  code.selection = new Selection(new Position(0, 3), new Position(0, 3));
  await registered['visualdocdir.insertCodeLink'](code);
  assert.equal(code.document.lines[0], 'int x = 1;');
  const md = makeEditor('/w/Doc/text.md', '// dd:');
  vscode.window.activeTextEditor = md;
  changeListener({ document: md.document, reason: undefined, contentChanges: [{ text: ':', rangeLength: 0, range: new Range(new Position(0, 5), new Position(0, 5)) }] });
  await settle();
  assert.equal(ui.picks.length, n);
  assert.equal(ui.infos.at(-1), 'DocDir links can only be inserted in comments of source code.');
});

test('the setting linkSearch turns the trigger off', async () => {
  const n = ui.picks.length;
  const editor = makeEditor('/w/src/main.c', '// dd:');
  vscode.window.activeTextEditor = editor;
  client.doc = editor.document;
  ui.config.linkSearch = false;
  changeListener({ document: editor.document, reason: undefined, contentChanges: [{ text: ':', rangeLength: 0, range: new Range(new Position(0, 5), new Position(0, 5)) }] });
  await settle();
  assert.equal(ui.picks.length, n);
  delete ui.config.linkSearch;
});
