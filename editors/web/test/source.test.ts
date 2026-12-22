// Source editor (PLT-007): pure helpers, and the bundle in jsdom with a
// stand-in for the app's server (`/src`).

import { test } from 'node:test';
import * as assert from 'node:assert/strict';
import * as fs from 'node:fs';
import * as path from 'node:path';

import { JSDOM } from 'jsdom';

import { fitting, plainHover, snippetTemplate, withoutAltGr } from '../src/sourcelib';

const bundle = path.resolve(__dirname, '../../../..', 'editors/vscode/media/source.js');
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

test('Windows: Ctrl+Alt+character stays free for AltGr', () => {
  const keys = [{ key: 'Ctrl-Alt-[' }, { key: 'Mod-Alt-\\' }, { key: 'Ctrl-Alt-h' }, { key: 'Mod-Alt-ArrowUp' }, { key: 'Mod-[' }, { key: 'Alt-l' }, { key: 'Ctrl-Alt--' }, { key: 'Mod-Alt-x', win: 'Alt-x' }];
  assert.deepEqual(withoutAltGr(keys, true).map((k) => k.key), ['Mod-Alt-ArrowUp', 'Mod-[', 'Alt-l', 'Mod-Alt-x']);
  assert.equal(withoutAltGr(keys, false).length, keys.length);
});

test('completion items are filtered by what was typed after dd:', () => {
  const items = [
    { label: 'Notbremsung', filterText: 'dd:Notbremsung Req/REQ-001 urn:uuid:1111' },
    { label: 'Übergang Warnung', filterText: 'dd:Übergang Warnung Req/REQ-002 urn:uuid:2222' },
  ];
  const labels = (typed: string) => fitting(items, typed).map((i) => i.label);
  assert.deepEqual(labels('dd:'), ['Notbremsung', 'Übergang Warnung']);
  assert.deepEqual(labels('dd:über'), ['Übergang Warnung']);
  assert.deepEqual(labels('dd:req-001'), ['Notbremsung']);
  assert.deepEqual(labels('urn:uuid:22'), ['Übergang Warnung']);
  assert.deepEqual(labels('dd:nichts'), []);
});

test('LSP snippets become CodeMirror templates', () => {
  assert.equal(snippetTemplate('dd:urn:uuid:1?rel=${1:implement}'), 'dd:urn:uuid:1?rel=${1:implement}');
  assert.equal(snippetTemplate('language: ${1|de_DE,en_US|}'), 'language: ${1:de_DE}');
  assert.equal(snippetTemplate('a $1 b $0'), 'a ${1:} b ${999:}');
  assert.equal(snippetTemplate('{x} \\$1'), '\\{x\\} $1');
});

test('hover text is shown without Markdown', () => {
  assert.equal(plainHover('**REQ-1** _draft_\n\n> `x_y`'), 'REQ-1 draft\nx_y');
  assert.equal(plainHover(null), '');
});

test('source editor shows names and diagnostics and saves with LF', async (t) => {
  if (!fs.existsSync(bundle)) {
    t.skip('editor bundle not available');
    return;
  }
  const urn = 'urn:uuid:00000000-0000-4000-8000-000000000001';
  const text = `Siehe [x](dd:${urn}).\n\rrest\n`;
  const link = text.indexOf('dd:');
  const analysis = {
    diagnostics: [{ range: { start: { line: 0, character: link }, end: { line: 0, character: link + 10 } }, severity: 'warning', message: 'Ziel fehlt' }],
    hints: [{ line: 0, character: text.indexOf(')'), label: 'Einleitung' }],
  };
  const requests: any[] = [];
  const dom = new JSDOM(
    `<!DOCTYPE html><html lang="de"><head><meta name="vdd-path" content="/d/text.md"><meta name="vdd-line" content="0"></head><body>
     <span id="src-doc"></span><span id="src-tabs"></span><span id="src-state"></span><button id="src-visual" hidden></button><button id="src-save"></button>
     <div id="src-path"></div><div id="src-edit"></div><div id="src-hover"></div><ul id="src-diags"></ul></body></html>`,
    { runScripts: 'outside-only', pretendToBeVisual: true, url: 'http://127.0.0.1/source' },
  );
  const w = dom.window as any;
  // jsdom lacks layout; CodeMirror only needs these to exist.
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ left: 0, right: 0, top: 0, bottom: 0, width: 0, height: 0 });
  w.fetch = async (_url: string, init: any) => {
    const req = JSON.parse(init.body);
    requests.push(req);
    const result =
      req.op === 'load'
        ? { text, crlf: false, file: 'text.md', dir: '/d', siblings: ['text.md', 'name.txt'], readOnly: false, visual: null, document: 'Spec', analysis }
        : req.op === 'hover'
          ? null
          : analysis;
    return { ok: true, json: async () => ({ result }) };
  };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  await sleep(50);
  const doc = w.document;
  assert.equal(doc.querySelector('.t-hint')?.textContent.trim(), 'Einleitung');
  assert.ok(doc.querySelector('.t-link'), 'link is marked');
  assert.equal(doc.querySelector('#src-diags li.warning')?.textContent, `1:${link + 1}  Ziel fehlt`);
  assert.equal(doc.querySelectorAll('#src-tabs button').length, 2);
  assert.equal(doc.querySelector('#src-state').textContent, 'gespeichert');

  // Pasted Windows text gets LF, a lone CR of the file stays.
  const paste = new w.Event('paste', { bubbles: true, cancelable: true });
  paste.clipboardData = { getData: (type: string) => (type === 'text/plain' ? 'A\r\nB\r\n' : ''), types: ['text/plain'] };
  doc.querySelector('.cm-content').dispatchEvent(paste);
  assert.equal(doc.querySelector('#src-state').textContent, '● ungespeichert');
  w.dispatchEvent(new w.KeyboardEvent('keydown', { key: 's', ctrlKey: true, cancelable: true }));
  await sleep(20);
  assert.equal(requests.find((r) => r.op === 'save')?.text, `A\nB\n${text}`);
  assert.equal(doc.querySelector('#src-state').textContent, 'gespeichert');
  w.close();
});
