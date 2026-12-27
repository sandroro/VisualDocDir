// End-to-end test of the editor bundle in jsdom with the real document model
// of doc/VDDReq (produced by `vdd document`).

import { test } from 'node:test';
import * as assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';

import { JSDOM } from 'jsdom';

const repo = path.resolve(__dirname, '../../../..');
const bundle = path.join(repo, 'editors/vscode/media/editor.js');

function model(): any | null {
  try {
    const out = execFileSync('cargo', ['run', '-q', '-p', 'vdd-cli', '--', 'document', 'doc/VDDReq'], {
      cwd: repo,
      env: { ...process.env, VDD_LANG: 'de' },
      maxBuffer: 64 * 1024 * 1024,
    });
    return JSON.parse(out.toString('utf8'));
  } catch {
    return null;
  }
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
/** Objects of the page's realm compare by their content. */
const plain = (v: any) => JSON.parse(JSON.stringify(v));

test('editor renders the specification and saves edited fragments only', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  // jsdom lacks layout; ProseMirror only needs these to exist.
  w.document.getSelection = w.document.getSelection ?? (() => null);
  w.Element.prototype.scrollIntoView = () => {};
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  w.vddHost = { post: (msg: any) => sent.push(msg), onMessage: (cb: any) => (receive = cb) };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  assert.equal(sent[0].type, 'ready');

  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  const sections = doc.querySelectorAll('.vdd-fragment');
  assert.equal(sections.length, m.fragments.length);

  // Section numbers and speaking names of `[][Ref]` links (REF-001).
  const req = m.fragments.findIndex((f: any) => f.alias === 'Req');
  assert.equal(doc.querySelector(`[data-index="${req}"] .vdd-number`).textContent, '5');
  const autorefs = Array.from(doc.querySelectorAll('.vdd-autoref')).map((e: any) => e.textContent);
  assert.ok(autorefs.includes('§ 5'), autorefs.join(', '));
  // The figure with its PlantUML source is shown read-only.
  assert.ok(doc.querySelector('.vdd-foreign-diagram .vdd-diagram-source').value.includes('@startuml'));
  // Reference definitions show speaking names instead of UUIDs.
  const refdefNames = Array.from(doc.querySelectorAll('.vdd-refdefs .vdd-link')).map((e: any) => e.textContent);
  assert.ok(refdefNames.includes('Dialog bei referenzierten Elementen'), refdefNames.join(', '));

  // Type into requirement STR-001.
  const view = w.vddView;
  const idx = m.fragments.findIndex((f: any) => f.alias === 'STR-001');
  let pos = 0;
  for (let i = 0; i < idx; i++) pos += view.state.doc.child(i).nodeSize;
  // fragment start + paragraph start → first text position
  view.dispatch(view.state.tr.insertText('Neu: ', pos + 2));
  await sleep(700);
  const saves = sent.filter((s) => s.type === 'save');
  assert.equal(saves.length, 1, JSON.stringify(saves));
  assert.equal(saves[0].file, 'text.md');
  assert.ok(saves[0].dir.endsWith('STR-001!'), saves[0].dir);
  assert.equal(saves[0].text, 'Neu: ' + m.fragments[idx].source.replace('Neu: ', ''));

  // Deleting across fragment boundaries is refused (structure changes go
  // through explicit commands).
  const before = view.state.doc.childCount;
  view.dispatch(view.state.tr.delete(pos - 3, pos + 5));
  assert.equal(view.state.doc.childCount, before);

  // External change of another fragment updates the editor without saving it.
  const other = m.fragments.findIndex((f: any) => f.alias === 'STR-002');
  const m2 = JSON.parse(JSON.stringify(m));
  m2.fragments[other].source = 'Extern geändert.\n';
  receive({ type: 'update', model: m2 });
  await sleep(700);
  assert.ok(doc.querySelector(`[data-index="${other}"]`).textContent.includes('Extern geändert.'));
  assert.equal(sent.filter((s) => s.type === 'save').length, 1);
});

test('structure operations: insert via menu, delete with link dialog and preview', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  const sn06 = m.fragments.find((f: any) => f.alias === 'SN-06');
  const sn15 = m.fragments.find((f: any) => f.alias === 'SN-15');
  const plan = { edits: [{ path: sn15.dir + '/x' }], renames: [], creates: [], deletes: [sn06.dir], lineage: [], lineageFile: null, focus: null };
  // Simulated host: answers requests like the VS Code extension.
  w.vddHost = {
    post: (msg: any) => {
      sent.push(msg);
      const reply = (result: any) => setTimeout(() => receive({ type: 'response', id: msg.id, result }), 0);
      if (msg.type === 'rpc' && msg.method === 'vdd/planInsert') reply(plan);
      if (msg.type === 'rpc' && msg.method === 'vdd/newFragmentForm')
        reply({
          id: 'SN-26',
          neighbour: [
            { key: 'type', values: [], pattern: null, multiple: false, complex: false, doc: null, value: 'requirement' },
            { key: 'req:status', values: ['draft', 'approved'], pattern: null, multiple: false, complex: false, doc: null, value: 'draft' },
            { key: 'shortText', values: [], pattern: null, multiple: false, complex: false, doc: null, value: null },
          ],
          types: [
            {
              name: 'Kapitel',
              description: 'Abschnitt mit Einleitung',
              kind: 'section',
              origin: 'builtin',
              dir: '/types/Kapitel',
              fields: [],
            },
            {
              name: 'Testfall',
              description: 'Ein Testfall',
              kind: 'text',
              origin: 'project',
              dir: '/repo/.vdd/types/Testfall',
              fields: [{ key: 'tc:level', values: ['unit', 'system'], pattern: null, multiple: false, complex: false, doc: null, value: 'system' }],
            },
          ],
          typesDir: '/repo/.vdd/types',
          warnings: ['Konfigurationsordner nicht gefunden: /fehlt'],
        });
      if (msg.type === 'rpc' && msg.method === 'vdd/swapImpact')
        reply({
          a: { name: 'Fortlaufendes Dokument', aliasPath: 'VDDReq/SN/SN-06', dir: sn06.dir, kind: 'text', urn: sn06.urn },
          b: { name: 'Vorheriges', aliasPath: 'VDDReq/SN/SN-05', dir: msg.params.other, kind: 'text', urn: 'urn:b' },
          idA: 'SN-06',
          idB: 'SN-05',
          links: [
            {
              id: { path: '/req1/relations.list', byte: 0 },
              kind: 'relation',
              rel: 'refine',
              from: { name: 'Req 1', aliasPath: 'VDDReq/Req/R1', dir: '/req1', kind: 'text', urn: 'urn:r1' },
              to: { name: 'Fortlaufendes Dokument', aliasPath: 'VDDReq/SN/SN-06', dir: sn06.dir, kind: 'text', urn: sn06.urn },
            },
          ],
          mentions: [
            { path: '/doc/a/text.md', byte: 10, old: 'SN-06', new: 'SN-05', line: 3, text: 'wie in SN-06 beschrieben', col: 7, place: 'A', aliasPath: 'VDDReq/A' },
            { path: '/src/main.c', byte: 3, old: 'SN-05', new: 'SN-06', line: 1, text: '// SN-05: dd:x', col: 3, place: 'main.c', aliasPath: null },
          ],
          labels: 1,
        });
      if (msg.type === 'rpc' && msg.method === 'vdd/planSwapIds') reply(plan);
      if (msg.type === 'rpc' && msg.method === 'vdd/deleteImpact')
        reply({
          target: { name: 'Fortlaufendes Dokument', aliasPath: 'VDDReq/SN/SN-06', dir: sn06.dir, kind: 'text', urn: sn06.urn },
          count: 1,
          links: [1, 2].map((i) => ({
            id: { path: `/req${i}/relations.list`, byte: 0 },
            kind: 'relation',
            rel: 'refine',
            from: { name: `Req ${i}`, aliasPath: `VDDReq/Req/R${i}`, dir: `/req${i}`, kind: 'text', urn: `urn:r${i}` },
            to: { name: 'Fortlaufendes Dokument', aliasPath: 'VDDReq/SN/SN-06', dir: sn06.dir, kind: 'text', urn: sn06.urn },
          })),
        });
      if (msg.type === 'rpc' && msg.method === 'vdd/searchFragments')
        reply([
          { name: 'Fortlaufendes Dokument', aliasPath: 'VDDReq/SN/SN-06', dir: sn06.dir, urn: sn06.urn, kind: 'text' },
          { name: 'Visuelles Editieren', aliasPath: 'VDDReq/SN/SN-15', dir: sn15.dir, urn: sn15.urn, kind: 'text' },
        ]);
      if (msg.type === 'rpc' && msg.method === 'vdd/planDelete') reply(plan);
      if (msg.type === 'execute') reply(true);
    },
    onMessage: (cb: any) => (receive = cb),
  };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  const click = (e: any) => e.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const button = (text: string) => Array.from(doc.querySelectorAll('button')).find((b: any) => b.textContent.startsWith(text)) as any;

  // Fragment menu of SN-06: short, grouped (EDT-019) → Einfügen → "Text danach".
  const idx = m.fragments.indexOf(sn06);
  click(doc.querySelector(`[data-index="${idx}"] .vdd-menu-button`));
  const items = Array.from(doc.querySelectorAll('.vdd-menu button')).map((b: any) => b.firstChild.textContent);
  assert.deepEqual(
    items,
    ['Einfügen', 'Anordnen', 'Umwandeln', 'Meta und Relationen…', 'Annotation hinzufügen…', 'Quelltext bearbeiten', 'Traceability', 'Git', 'Löschen…'],
  );
  // Document-wide entries are not in the fragment menu.
  assert.ok(!items.some((i) => /Vorlage|DocDir-Ansicht|vereinheitlichen/.test(i)));
  click(button('Einfügen'));
  const sub = Array.from(doc.querySelectorAll('.vdd-submenu button')).map((b: any) => b.firstChild.textContent);
  assert.ok(sub.includes('Abschnitt danach') && sub.includes('Diagramm') && sub.includes('Annotation (Kommentar)…'), sub.join(', '));
  assert.ok(button('Text danach').textContent.includes('Strg+Enter'), 'effective shortcut as hint');
  click(button('Text danach'));
  await sleep(20);
  // Create dialog (STR-015): default as the neighbour, ID suggested, fields to fill.
  const dlg = doc.querySelector('.vdd-new-fragment');
  assert.ok(dlg, 'create dialog');
  assert.equal(dlg.querySelector('h2').textContent, 'Neuer Text');
  const typeSel = dlg.querySelector('#vdd-new-type');
  assert.equal(typeSel.options[0].textContent, 'Wie Nachbarelement (Standard)');
  assert.equal(typeSel.options[2].textContent, 'Testfall (Projekt)');
  assert.equal(dlg.querySelector('#vdd-new-name').value, 'SN-26');
  assert.ok(dlg.querySelector('#vdd-new-title').hidden, 'no heading for texts');
  assert.ok(dlg.textContent.includes('Konfigurationsordner nicht gefunden'));
  assert.equal(dlg.querySelector('#vdd-new-req-status').value, 'draft');
  dlg.querySelector('#vdd-new-shortText').value = 'Neu';
  // A section type asks for the heading.
  typeSel.value = '0';
  typeSel.dispatchEvent(new w.Event('change'));
  assert.equal(dlg.querySelector('h2').textContent, 'Neuer Abschnitt');
  assert.ok(!dlg.querySelector('#vdd-new-title').hidden);
  // Back to the neighbour's fields, then create with Enter.
  typeSel.value = '';
  typeSel.dispatchEvent(new w.Event('change'));
  const short = dlg.querySelector('#vdd-new-shortText');
  short.value = 'Neuer Text';
  short.dispatchEvent(new w.KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  await sleep(20);
  const ins = sent.find((s) => s.method === 'vdd/planInsert');
  assert.equal(ins.params.dir, sn06.dir);
  assert.equal(ins.params.placement, 'after');
  assert.equal(ins.params.content.kind, 'text');
  assert.equal(ins.params.alias, undefined, 'suggested ID = default numbering');
  assert.equal(ins.params.meta.shortText, 'Neuer Text');
  assert.equal(ins.params.meta.type, 'requirement');
  assert.equal(ins.params.fragmentType, undefined);
  assert.ok(sent.some((s) => s.type === 'execute'));

  // With a type: its fields, its directory, an own name.
  sent.length = 0;
  click(doc.querySelector(`[data-index="${idx}"] .vdd-menu-button`));
  click(button('Einfügen'));
  click(button('Text danach'));
  await sleep(20);
  const dlg2 = doc.querySelector('.vdd-new-fragment');
  dlg2.querySelector('#vdd-new-type').value = '1';
  dlg2.querySelector('#vdd-new-type').dispatchEvent(new w.Event('change'));
  assert.equal(dlg2.querySelector('#vdd-new-tc-level').value, 'system');
  assert.equal(dlg2.querySelector('#vdd-new-shortText'), null);
  dlg2.querySelector('#vdd-new-name').value = 'TC-01';
  click(Array.from(dlg2.querySelectorAll('button')).find((b: any) => b.textContent === 'Anlegen'));
  await sleep(20);
  const ins2 = sent.find((s) => s.method === 'vdd/planInsert');
  assert.equal(ins2.params.fragmentType, '/repo/.vdd/types/Testfall');
  assert.equal(ins2.params.alias, 'TC-01');
  assert.equal(ins2.params.meta['tc:level'], 'system');

  // Numbered IDs (STR-016): "up" swaps the IDs after a preview; mentions can be left out.
  sent.length = 0;
  click(doc.querySelector(`[data-index="${idx}"] .vdd-menu-button`));
  click(button('Anordnen'));
  click(button('ID mit vorheriger tauschen'));
  await sleep(20);
  const swapReq = sent.find((s) => s.method === 'vdd/swapImpact');
  assert.equal(swapReq.params.dir, sn06.dir);
  assert.ok(!sent.some((s) => s.method === 'vdd/planMove'), 'no move on numbered levels');
  const swapDlg = doc.querySelector('.vdd-swap');
  assert.ok(swapDlg, 'preview first');
  assert.ok(swapDlg.textContent.includes('Links auf beide (1)') && swapDlg.textContent.includes('Erwähnungen im Klartext (2)'));
  assert.ok(swapDlg.textContent.includes('1 Referenzlabels'));
  assert.equal(swapDlg.querySelector('.vdd-swap-row del').textContent, 'SN-06');
  assert.equal(swapDlg.querySelector('.vdd-swap-row ins').textContent, 'SN-05');
  const boxes = swapDlg.querySelectorAll('.vdd-swap-mention');
  boxes[1].checked = false;
  click(button('Tauschen'));
  await sleep(20);
  const swapPlan = sent.find((s) => s.method === 'vdd/planSwapIds');
  assert.equal(swapPlan.params.mentions.length, 1);
  assert.equal(swapPlan.params.mentions[0].path, '/doc/a/text.md');
  assert.ok(sent.some((s) => s.type === 'execute'));

  // Delete: dialog lists both links, "update" needs a target from the search.
  click(doc.querySelector(`[data-index="${idx}"] .vdd-menu-button`));
  click(button('Löschen…'));
  await sleep(20);
  assert.equal(doc.querySelectorAll('.vdd-impact-row').length, 2);
  click(button('Vorschau…'));
  await sleep(20);
  assert.ok(doc.querySelector('.vdd-toast-error'), 'target required for update');
  const search = doc.querySelector('.vdd-delete input[type=search]');
  search.value = 'SN';
  search.dispatchEvent(new w.Event('input'));
  await sleep(300);
  const results = Array.from(doc.querySelectorAll('.vdd-result')).map((b: any) => b.firstChild.textContent);
  assert.deepEqual(results, ['Visuelles Editieren'], 'the deleted fragment is not offered as target');
  click(doc.querySelector('.vdd-result'));
  // Second link: remove instead of update.
  const selects = doc.querySelectorAll('.vdd-impact-row select');
  selects[1].value = 'remove';
  selects[1].dispatchEvent(new w.Event('change'));
  click(button('Vorschau…'));
  await sleep(20);
  const del = sent.find((s) => s.method === 'vdd/planDelete');
  assert.equal(del.params.resolutions[0].resolution.action, 'update');
  assert.equal(del.params.resolutions[0].resolution.urn, sn15.urn);
  assert.equal(del.params.resolutions[1].resolution.action, 'remove');
  // Preview shows deleted directory and changed file, then executes.
  assert.equal(doc.querySelectorAll('.vdd-plan li').length, 2);
  const executes = sent.filter((s) => s.type === 'execute').length;
  click(doc.querySelector('.vdd-dialog .vdd-primary.vdd-danger'));
  await sleep(20);
  assert.equal(sent.filter((s) => s.type === 'execute').length, executes + 1);
});

test('incoming links list who references a fragment', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  const scrolled: string[] = [];
  w.Element.prototype.scrollIntoView = function () {
    scrolled.push(this.getAttribute('data-index'));
  };
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  w.vddHost = { post: (msg: any) => sent.push(msg), onMessage: (cb: any) => (receive = cb) };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;

  const idx = m.fragments.findIndex((f: any) => f.alias === 'SN-02');
  const badge = doc.querySelector(`[data-index="${idx}"] .vdd-incoming`);
  badge.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const all = Array.from(doc.querySelectorAll('.vdd-menu button')) as any[];
  // First entry: filter dialog (REF-012), then the sources.
  assert.ok(all[0].textContent.startsWith('Filtern'));
  const entries = all.slice(1);
  assert.equal(entries.length, m.fragments[idx].incoming);
  const labels = entries.map((b) => b.firstChild.textContent);
  assert.ok(labels.includes('Automatische Fragmentstruktur'), labels.join(', '));
  assert.ok(entries[0].textContent.includes('Relation (refine)'), entries[0].textContent);
  // A source in the same document: scroll there, no file is opened.
  const target = entries.find((b) => b.firstChild.textContent === 'Automatische Fragmentstruktur');
  target.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const str001 = m.fragments.findIndex((f: any) => f.alias === 'STR-001');
  assert.equal(scrolled.pop(), String(str001));
  assert.ok(!sent.some((s) => s.type === 'openFile'));
});

test('source toggle, link insertion and structural undo', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  const sn15 = m.fragments.find((f: any) => f.alias === 'SN-15');
  // jsdom has no layout; ProseMirror asks for coordinates when scrolling.
  const rect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = rect;
  w.Element.prototype.getClientRects = () => [];
  w.vddHost = {
    post: (msg: any) => {
      sent.push(msg);
      const reply = (result: any) => setTimeout(() => receive({ type: 'response', id: msg.id, result }), 0);
      if (msg.type === 'rpc' && msg.method === 'vdd/searchFragments')
        reply([{ name: 'Visuelles Editieren', aliasPath: 'VDDReq/SN/SN-15', dir: sn15.dir, urn: sn15.urn, kind: 'text' }]);
      if (msg.type === 'undo') reply(true);
    },
    onMessage: (cb: any) => (receive = cb),
  };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  const view = w.vddView;
  const click = (e: any) => e.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const menuItem = (index: number, label: string) => {
    click(doc.querySelector(`[data-index="${index}"] .vdd-menu-button`));
    const b = Array.from(doc.querySelectorAll('.vdd-menu button')).find((x: any) => x.firstChild.textContent === label);
    assert.ok(b, `menu item ${label}`);
    click(b);
  };
  const idx = m.fragments.findIndex((f: any) => f.alias === 'STR-007');
  const src = m.fragments[idx].source;

  // Source mode shows the complete Markdown in one block …
  menuItem(idx, 'Quelltext bearbeiten');
  const frag = () => view.state.doc.child(idx);
  assert.equal(frag().childCount, 1);
  assert.equal(frag().textContent + '\n', src);
  // … and back to visual editing without any change to save.
  menuItem(idx, 'Visuell bearbeiten');
  assert.ok(frag().childCount > 1);
  await sleep(700);
  assert.equal(sent.filter((s) => s.type === 'save').length, 0);

  // Link insertion at the start of the requirement text.
  let pos = 0;
  for (let i = 0; i < idx; i++) pos += view.state.doc.child(i).nodeSize;
  const sel = w.vddView.state.selection.constructor.near(view.state.doc.resolve(pos + 2));
  view.dispatch(view.state.tr.setSelection(sel));
  click(doc.querySelector('[data-tool="link"]'));
  const search = doc.querySelector('.vdd-picker input[type=search]');
  const rel = doc.querySelector('.vdd-picker input[type=text]');
  rel.value = 'see';
  search.value = 'SN-15';
  search.dispatchEvent(new w.Event('input'));
  await sleep(250);
  search.dispatchEvent(new w.KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  await sleep(700);
  const save = sent.find((s) => s.type === 'save');
  assert.ok(save, 'fragment saved');
  assert.ok(save.text.startsWith('[][SN-15]Ein Text'), save.text);
  assert.ok(save.text.endsWith(`[SN-15]: dd:${sn15.urn}?rel=see\n`), save.text);
  // The new link shows the speaking name immediately.
  const chips = Array.from(doc.querySelectorAll(`[data-index="${idx}"] .vdd-autoref`)).map((e: any) => e.textContent);
  assert.ok(chips.includes('Visuelles Editieren'), chips.join(', '));

  // Ctrl+Z without text history undoes the last structure change.
  view.dispatch(view.state.tr.setMeta('addToHistory', false));
  const undoKey = new w.KeyboardEvent('keydown', { key: 'z', ctrlKey: true, bubbles: true });
  // Exhaust text history, then the next Ctrl+Z goes to the host.
  for (let i = 0; i < 10; i++) view.dom.dispatchEvent(undoKey);
  await sleep(20);
  assert.ok(sent.some((s) => s.type === 'undo'), 'structural undo requested');
});

test('navigation pane, search and toolbar', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  const rect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = rect;
  w.Element.prototype.getClientRects = () => [];
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  const sn15 = m.fragments.find((f: any) => f.alias === 'SN-15');
  w.vddHost = {
    post: (msg: any) => {
      sent.push(msg);
      const reply = (result: any) => setTimeout(() => receive({ type: 'response', id: msg.id, result }), 0);
      if (msg.type === 'rpc' && msg.method === 'vdd/searchFragments')
        reply([
          { name: 'Fremd', aliasPath: 'Other/X', dir: '/elsewhere/10_X', urn: 'urn:uuid:00000000-0000-4000-8000-000000000000', kind: 'text' },
          { name: 'Visuelles Editieren', aliasPath: 'VDDReq/SN/SN-15', dir: sn15.dir, urn: sn15.urn, kind: 'text' },
        ]);
    },
    onMessage: (cb: any) => (receive = cb),
  };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  const view = w.vddView;
  const click = (e: any) => e.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const current = () => view.state.doc.resolve(view.state.selection.from).index(0);

  // Outline: one entry per section, with number and name.
  const sections = m.fragments.filter((f: any) => f.kind === 'section' && f.depth > 0);
  const entries = doc.querySelectorAll('.vdd-outline-entry');
  assert.equal(entries.length, sections.length);
  const target = m.fragments.findIndex((f: any) => f === sections[3]);
  const entry = doc.querySelector(`.vdd-outline-entry[data-index="${target}"]`);
  assert.ok(entry.textContent.includes(sections[3].name));
  click(entry);
  assert.equal(current(), target, 'cursor in the chosen section');
  assert.ok(entry.parentElement.classList.contains('vdd-current'));

  // Search: hits of this document first; Enter jumps there.
  doc.querySelector('[data-tool="search"]').dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const search = doc.querySelector('.vdd-nav-search');
  assert.equal(doc.activeElement, search);
  search.value = 'Editieren';
  search.dispatchEvent(new w.Event('input'));
  await sleep(250);
  const hits = Array.from(doc.querySelectorAll('.vdd-nav-results .vdd-result')).map((e: any) => e.firstChild.textContent);
  assert.deepEqual(hits, ['Visuelles Editieren', 'Fremd']);
  search.dispatchEvent(new w.KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  assert.equal(m.fragments[current()].alias, 'SN-15');
  // A hit in another document asks the host to open it there.
  click(doc.querySelectorAll('.vdd-nav-results .vdd-result')[1]);
  assert.equal(sent.find((s) => s.type === 'openFragment')?.dir, '/elsewhere/10_X');

  // Alt+N hides and shows the navigation pane.
  const altN = () => doc.dispatchEvent(new w.KeyboardEvent('keydown', { key: 'n', code: 'KeyN', altKey: true, bubbles: true }));
  assert.ok(doc.body.classList.contains('vdd-nav-open'));
  altN();
  assert.ok(!doc.body.classList.contains('vdd-nav-open'));
  altN();
  assert.ok(doc.body.classList.contains('vdd-nav-open'));

  // Toolbar: shortcuts in the tooltips, marks applied to the selection.
  const tool = (id: string) => doc.querySelector(`[data-tool="${id}"]`);
  assert.equal(tool('bold').title, 'Fett (Strg+B)');
  assert.ok(tool('insert').title.endsWith('(Alt+I)'), tool('insert').title);
  assert.ok(tool('document').title.endsWith('(Alt+D)'));
  // Compact toolbar: insertion, arrangement, meta and delete are in menus (EDT-019).
  for (const gone of ['section', 'up', 'meta', 'delete', 'docdir', 'list', 'view']) assert.equal(tool(gone), null, gone);
  assert.ok(doc.querySelectorAll('[data-tool]').length <= 17);
  let pos = 0;
  const idx = m.fragments.findIndex((f: any) => f.alias === 'STR-007');
  for (let i = 0; i < idx; i++) pos += view.state.doc.child(i).nodeSize;
  const Sel = view.state.selection.constructor;
  const start = Sel.near(view.state.doc.resolve(pos + 2)).from;
  view.dispatch(view.state.tr.setSelection(Sel.create(view.state.doc, start, start + 4)));
  click(tool('bold'));
  assert.ok(tool('bold').classList.contains('vdd-on'));
  await sleep(700);
  const save = sent.find((s) => s.type === 'save');
  assert.ok(save && save.text.startsWith('**Ein** Text'), save?.text);
});

test('phase 2: meta form, insert menu, views, preview, outline drag and drop, split', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  const rect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = rect;
  w.Element.prototype.getClientRects = () => [];
  // One fragment in a view, one with a comment.
  const str7 = m.fragments.findIndex((f: any) => f.alias === 'STR-007');
  m.fragments[str7].views = ['intern'];
  m.fragments[str7].annotations = [{ dirName: '@Note', dir: m.fragments[str7].dir + '/@Note', itemLevel: false, file: 'text.md', text: 'Bitte prüfen', severity: null }];
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  w.vddHost = {
    post: (msg: any) => {
      sent.push(msg);
      const reply = (result: any) => setTimeout(() => receive({ type: 'response', id: msg.id, result }), 0);
      if (msg.type === 'rpc' && msg.method === 'vdd/metaForm')
        reply({
          fields: [
            { key: 'author', values: [], pattern: null, multiple: false, complex: false, doc: null, value: null },
            { key: 'glo:term', values: [], pattern: null, multiple: false, complex: false, doc: null, value: null },
            { key: 'req:category', values: ['functional', 'non-functional', 'interface', 'constraint'], pattern: null, multiple: false, complex: false, doc: null, value: null },
            { key: 'req:priority', values: ['must', 'should', 'could', 'wont'], pattern: null, multiple: false, complex: false, doc: null, value: 'should' },
            { key: 'req:status', values: ['draft', 'approved'], pattern: null, multiple: false, complex: false, doc: 'Status', value: 'draft' },
            { key: 'shortText', values: [], pattern: null, multiple: false, complex: false, doc: null, value: 'Alt' },
            { key: 'type', values: [], pattern: null, multiple: false, complex: false, doc: null, value: 'requirement' },
          ],
          schemas: [
            { prefix: 'tc', namespace: 'urn:tc', declared: false, docUrn: null, docDir: null },
            { prefix: 'glo', namespace: 'urn:glo', declared: true, docUrn: null, docDir: null },
            { prefix: 'req', namespace: 'urn:req', declared: true, docUrn: null, docDir: null },
          ],
          itemType: null,
          classes: [],
          metaFile: 'meta.yaml',
          views: ['intern'],
        });
      else if (msg.type === 'rpc') reply({ edits: [], renames: [], creates: [], deletes: [], lineage: [], lineageFile: null, focus: null });
      if (msg.type === 'execute') reply(true);
    },
    onMessage: (cb: any) => (receive = cb),
  };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  m.docdirLacks = { mermaid: 'Grund' };
  const warned = m.fragments.find((f: any) => f.depth > 1 && f.urn);
  warned.docdirProblem = { severity: 'warning', message: 'Braucht ein neueres DocDir' };
  receive({ type: 'load', model: m, lang: 'de' });
  assert.equal(w.document.querySelector(`[data-index="${m.fragments.indexOf(warned)}"] > .vdd-docdir-banner`)?.textContent, 'Braucht ein neueres DocDir');
  const doc = w.document;
  const view = w.vddView;
  const click = (e: any) => e.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const button = (sel: string, label: string) => Array.from(doc.querySelectorAll(sel)).find((x: any) => x.textContent.startsWith(label)) as any;
  const frag = (i: number) => doc.querySelector(`#editor [data-index="${i}"]`);

  // Comment badge and view chips in the margin (EDT-011, EDT-014).
  assert.ok(frag(str7).querySelector('.vdd-annotation-badge').textContent.includes('1'));
  assert.equal(frag(str7).querySelector('.vdd-views').textContent, 'intern');

  // Meta form: changed fields only are sent (EDT-009).
  click(frag(str7).querySelector('.vdd-menu-button'));
  click(button('.vdd-menu button', 'Meta und Relationen'));
  await sleep(20);
  const form = doc.querySelector('.vdd-meta-form');
  assert.ok(form, 'meta form');
  // Readable labels in schema order, the type's schema first, general after it.
  const labels = Array.from(form.querySelectorAll('.vdd-meta-label')).map((l: any) => l.textContent);
  assert.deepEqual(labels.slice(0, 3), ['Status', 'Priorität', 'Kategorie']);
  assert.ok(labels.indexOf('Kurztitel') > labels.indexOf('Kategorie'));
  assert.ok(!labels.includes('Begriff'), 'glossary fields wait under "Erweitert"');
  assert.ok(!labels.includes('Autor'), 'unset general fields are offered, not shown');
  assert.ok(!form.textContent.includes('req:'), 'no schema keys as labels');
  assert.ok(form.textContent.includes('Testfall'), 'schema to include');
  // Few short values: segmented control; the chosen one again clears it.
  const seg = (label: string) => button('.vdd-meta-form .vdd-segmented button', label);
  assert.equal(seg('Soll').getAttribute('aria-checked'), 'true');
  click(seg('Freigegeben'));
  click(seg('Soll'));
  assert.equal(seg('Soll').getAttribute('aria-checked'), 'false');
  // Longer values: selection list with readable names.
  assert.equal(form.querySelector('select#vdd-meta-req-category option[value="non-functional"]').textContent, 'Nicht funktional');
  // Hidden fields on request.
  click(button('.vdd-meta-form button', '+ Feld hinzufügen'));
  click(button('.vdd-menu button', 'Autor'));
  assert.ok(Array.from(form.querySelectorAll('.vdd-meta-label')).some((l: any) => l.textContent === 'Autor'));
  click(button('.vdd-meta-form button', 'Felder anzeigen'));
  assert.ok(Array.from(form.querySelectorAll('.vdd-meta-label')).some((l: any) => l.textContent === 'Begriff'));
  click(button('.vdd-meta-form button', 'Speichern'));
  await sleep(20);
  const planMeta = sent.find((s) => s.method === 'vdd/planMeta');
  assert.equal(JSON.stringify(planMeta.params.edit.fields), JSON.stringify({ 'req:priority': null, 'req:status': 'approved' }));

  // Menus of the root fragment: entries that do not apply leave no empty
  // lines – separators only between groups, never doubled, first or last.
  const separatorsClean = (m: any) => {
    const kinds = Array.from(m.children).map((c: any) => c.tagName);
    assert.ok(kinds.length && kinds[0] !== 'HR' && kinds[kinds.length - 1] !== 'HR', kinds.join());
    assert.ok(!kinds.some((k, i) => k === 'HR' && kinds[i + 1] === 'HR'), kinds.join());
  };
  click(doc.querySelector('[data-index="0"] .vdd-menu-button'));
  separatorsClean(doc.querySelector('.vdd-menu'));
  click(button('.vdd-menu button', 'Anordnen'));
  separatorsClean(doc.querySelector('.vdd-menu.vdd-submenu'));
  const arrangeRoot = Array.from(doc.querySelector('.vdd-menu.vdd-submenu').querySelectorAll('button')).map((b: any) => b.firstChild.textContent);
  assert.equal(arrangeRoot.join('|'), 'Kopieren nach…|Als Fragmenttyp speichern…', 'root: copy and save as type only');
  // The pointer takes the focus along: one highlighted entry.
  const traceItem = button('.vdd-menu:not(.vdd-submenu) button', 'Traceability');
  traceItem.dispatchEvent(new w.MouseEvent('mouseenter'));
  assert.equal(doc.activeElement, traceItem);
  doc.dispatchEvent(new w.KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  doc.activeElement.dispatchEvent(new w.KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  doc.body.dispatchEvent(new w.MouseEvent('mousedown', { bubbles: true }));
  assert.equal(doc.querySelectorAll('.vdd-menu').length, 0);
  // No UUIDs in tooltips.
  assert.ok(!doc.querySelector('[data-index="0"] .vdd-margin, [data-index="0"] [title]')?.getAttribute('title')?.includes('urn:'));

  // Insert menu: diagram with caption (EDT-008).
  click(frag(str7).querySelector('.vdd-menu-button'));
  click(button('.vdd-menu button', 'Einfügen'));
  // The submenu opens beside the entry; the context menu stays open.
  assert.equal(doc.querySelectorAll('.vdd-menu').length, 2);
  assert.ok(doc.querySelector('.vdd-menu.vdd-submenu'));
  assert.ok(button('.vdd-menu:not(.vdd-submenu) button', 'Einfügen').classList.contains('vdd-open'));
  click(button('.vdd-submenu button', 'Diagramm'));
  assert.equal(doc.querySelectorAll('.vdd-menu').length, 3, 'nested submenu');
  // A format the DocDir of the document does not draw is shown, but does nothing (CHK-005).
  const locked = button('.vdd-menu button', 'Mermaid');
  assert.equal(locked.getAttribute('aria-disabled'), 'true');
  assert.equal(locked.title, 'Grund');
  assert.ok(locked.textContent.includes('ab DocDir 1.2.0'), locked.textContent);
  click(locked);
  assert.equal(doc.querySelectorAll('.vdd-menu').length, 3, 'menu stays open');
  assert.ok(!doc.querySelector('.vdd-dialog'));
  click(button('.vdd-menu button', 'PlantUML'));
  assert.equal(doc.querySelectorAll('.vdd-menu').length, 0, 'all menus closed after choosing');
  const input = doc.querySelector('.vdd-dialog input');
  input.value = 'Ablauf';
  input.dispatchEvent(new w.KeyboardEvent('keydown', { key: 'Enter' }));
  await sleep(20);
  const ins = sent.find((s) => s.method === 'vdd/planInsert');
  assert.equal(ins.params.content.kind, 'diagram');
  assert.equal(ins.params.content.caption, 'Ablauf');
  assert.ok(ins.params.content.source.includes('@startuml'));

  // View filter hides fragments of other views.
  click(doc.querySelector('[data-tool="document"]'));
  click(button('.vdd-menu button', 'Nach View filtern'));
  click(button('.vdd-submenu button', 'intern'));
  assert.ok(!frag(str7).classList.contains('vdd-view-hidden'));
  // (all fragments without a view stay visible)
  assert.ok(!frag(0).classList.contains('vdd-view-hidden'));

  // Headings have the level of DocDir's export (EDT-001).
  const level = (alias: string) => doc.querySelector(`.vdd-fragment[data-index="${m.fragments.findIndex((f: any) => f.alias === alias)}"]`).getAttribute('data-level');
  assert.deepEqual([level('VDDReq'), level('Req'), level('STR')], ['1', '2', '3']);
  // Preview with table of contents (PRV-001), from the document menu.
  click(doc.querySelector('[data-tool="document"]'));
  click(button('.vdd-menu button', 'Vorschau'));
  const preview = doc.querySelector('.vdd-preview-page').shadowRoot;
  assert.ok(preview.querySelector('.vdd-preview-toc ol.toc > li > ol > li'), 'nested toc');
  // Structure and stylesheet of DocDir's HTML export (PRV-001).
  assert.ok(preview.querySelector('style').textContent.includes('--docdir-blue'));
  const heading = (tag: string, text: string) => Array.from(preview.querySelectorAll(tag) as any[]).some((e) => e.textContent.endsWith(text));
  assert.ok(heading('h2', '5 Anforderungen') && heading('h3', '5.1 Struktur und Dateisystem'), 'levels by depth');
  const margins = Array.from(preview.querySelectorAll('.shortName') as any[]).map((e) => e.textContent);
  assert.ok(margins.includes('S5 | Req') && margins.includes('STR-001') && margins.includes('T1 | Tbl'), margins.slice(0, 20).join(', '));
  assert.ok(preview.textContent.includes(m.fragments.find((f: any) => f.kind === 'section' && f.depth === 1).name));
  assert.ok(doc.documentElement.classList.contains('vdd-preview-open'), 'only the preview scrolls');
  click(button('.vdd-preview-bar button', 'Vorschau schließen'));
  assert.equal(doc.querySelector('.vdd-preview'), null);
  assert.ok(!doc.documentElement.classList.contains('vdd-preview-open'));

  // Outline drag and drop: drop into the middle moves the section inside (EDT-012).
  const entries = Array.from(doc.querySelectorAll('.vdd-outline-entry')) as any[];
  const [a, b] = [entries[1], entries[2]];
  const drag = (type: string, target: any, extra = {}) => {
    const e = new w.Event(type, { bubbles: true, cancelable: true });
    Object.assign(e, { clientY: 0, dataTransfer: { setData() {}, getData: () => a.getAttribute('data-index') }, ...extra });
    target.dispatchEvent(e);
  };
  drag('dragstart', a);
  drag('drop', b, { ctrlKey: true });
  await sleep(20);
  const copy = sent.find((s) => s.method === 'vdd/planCopy');
  assert.equal(copy.params.dir, m.fragments[Number(a.getAttribute('data-index'))].dir);
  assert.equal(copy.params.anchor, m.fragments[Number(b.getAttribute('data-index'))].dir);

  // Split at the cursor: the second paragraph starts the new part (STR-007).
  const intro = m.fragments.findIndex((f: any) => f.content.kind === 'markdown' && (f.source ?? '').split('\n\n').filter((x: string) => x.trim()).length >= 3 && !f.source.includes('['));
  let pos = 0;
  for (let i = 0; i < intro; i++) pos += view.state.doc.child(i).nodeSize;
  const node = view.state.doc.child(intro);
  const second = pos + 1 + node.child(0).nodeSize + 1;
  view.dispatch(view.state.tr.setSelection(view.state.selection.constructor.near(view.state.doc.resolve(second))));
  click(frag(intro).querySelector('.vdd-menu-button'));
  click(button('.vdd-menu button', 'Umwandeln'));
  click(button('.vdd-menu button', 'Hier teilen'));
  click(button('.vdd-dialog button', 'Teilen'));
  await sleep(20);
  const split = sent.find((s) => s.method === 'vdd/planSplit');
  assert.ok(split, 'split requested');
  assert.ok(m.fragments[intro].source.startsWith(split.params.first.split('\n')[0]));
  assert.ok(!split.params.first.includes(split.params.second.split('\n')[0]));
});

test('phase 3: rendered diagrams, build messages, DocDir view', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.Element.prototype.getClientRects = () => [];
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  w.vddHost = { post: (msg: any) => sent.push(msg), onMessage: (cb: any) => (receive = cb) };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  const diagram = m.fragments.find((f: any) => f.content.kind === 'object' && f.objectSource);
  const preview = () => doc.querySelector(`.vdd-diagram-preview[data-urn="${diagram.urn}"]`);
  assert.ok(preview().textContent.includes('noch keine Darstellung'));

  // Rendered object of the last build appears beside the source (EDT-008).
  receive({ type: 'buildOutput', available: true, time: '2026-11-25T12:00:00Z', objects: { [diagram.urn]: 'data:image/svg+xml,<svg/>' } });
  assert.equal(preview().querySelector('img').getAttribute('src'), 'data:image/svg+xml,<svg/>');
  assert.ok(!preview().querySelector('.vdd-stale'));
  // The preview shows the same picture and follows the next build (PRV-001).
  const press = (init: any) => doc.body.dispatchEvent(new w.KeyboardEvent('keydown', { bubbles: true, ...init }));
  press({ key: 'p', code: 'KeyP', altKey: true });
  const overlay = doc.querySelector('.vdd-preview');
  const reading = overlay.querySelector('.vdd-preview-page').shadowRoot;
  const img = () => Array.from(reading.querySelectorAll('img') as any[]).find((i: any) => i.getAttribute('src').startsWith('data:image/svg')) as any;
  assert.equal(img().getAttribute('src'), 'data:image/svg+xml,<svg/>');
  assert.ok(!reading.querySelector('.vdd-preview-missing'), 'no placeholder');
  assert.ok(!reading.querySelector('.vdd-preview-badge'));
  overlay.scrollTop = 120;
  receive({ type: 'buildOutput', available: true, time: 1764072000000, objects: { [diagram.urn]: 'data:image/svg+xml,<svg id="2"/>' }, outdated: [diagram.urn] });
  assert.equal(img().getAttribute('src'), 'data:image/svg+xml,<svg id="2"/>');
  assert.equal(overlay.scrollTop, 120);
  assert.ok(reading.querySelector('.vdd-preview-badge').textContent === 'veraltet', 'changed outside of the editor');
  assert.ok(preview().querySelector('.vdd-stale'));
  // The saved file contains the picture.
  (Array.from(overlay.querySelectorAll('button')) as any[]).find((b) => b.textContent.startsWith('Als HTML')).dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  await sleep(20);
  assert.ok(sent.find((s) => s.type === 'saveHtml').html.includes('src="data:image/svg+xml,'));
  // Without a picture: placeholder with the source.
  receive({ type: 'buildOutput', available: false, time: null, objects: {}, outdated: [] });
  assert.ok(reading.querySelector('.vdd-preview-missing details').textContent.includes('@startuml'));
  assert.ok(reading.textContent.includes('Wird vom nächsten HTML-Build von DocDir gezeichnet.'));
  (Array.from(overlay.querySelectorAll('button')) as any[]).find((b) => b.textContent === 'Vorschau schließen').dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  // "Build HTML" in the preview asks the host to build.
  (Array.from(preview().querySelectorAll('button')) as any[]).find((b) => b.textContent === 'HTML bauen').dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  assert.ok(sent.some((s) => s.type === 'build' && s.stage === 'html'));

  // Build messages at the element (CHK-002).
  const str1 = m.fragments.findIndex((f: any) => f.alias === 'STR-001');
  receive({ type: 'buildMessages', messages: { [m.fragments[str1].urn]: [{ severity: 'warning', message: 'DocDir: Abkürzung ohne Begriff' }] } });
  const banner = doc.querySelector(`#editor [data-index="${str1}"] .vdd-build-banner`);
  assert.ok(banner && banner.textContent.includes('Abkürzung ohne Begriff'));
  receive({ type: 'buildMessages', messages: {} });
  assert.equal(doc.querySelector(`#editor [data-index="${str1}"] .vdd-build-banner`), null);

  // DocDir view at the current element (EDT-015).
  doc.querySelector('[data-tool="document"]').dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  (Array.from(doc.querySelectorAll('.vdd-menu button')) as any[]).find((b) => b.textContent.startsWith('DocDir-HTML-Ansicht')).dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  assert.ok(sent.some((s) => s.type === 'showDocDir'));
  const shown = sent.filter((s) => s.type === 'showDocDir').length;
  doc.body.dispatchEvent(new w.KeyboardEvent('keydown', { key: 'h', code: 'KeyH', altKey: true, bubbles: true }));
  assert.equal(sent.filter((s) => s.type === 'showDocDir').length, shown + 1, 'Alt+H');
});

test('imported Jira issues: read only, Jira markup, link to the issue (IMP-004)', async (t) => {
  const base = path.join(require('node:os').tmpdir(), `vdd-web-import-${process.pid}`);
  const wd = path.join(base, '.vdd', 'import', 'Jira', 'workdir', 'DEMO');
  const write = (rel: string, text: string) => {
    fs.mkdirSync(path.dirname(path.join(wd, rel)), { recursive: true });
    fs.writeFileSync(path.join(wd, rel), text);
  };
  write('name.txt', 'urn:jira:project:1');
  write('type.txt', 'article');
  write('alias.txt', 'DEMO');
  write('text.md', '# Demo-Projekt');
  write('0000000001_1/name.txt', 'urn:jira:issue:1');
  write('0000000001_1/text.md', '# Anmeldung mit Zertifikat');
  write('0000000001_1/meta.json', '{"shortName":"DEMO-1","jira:status":"In Arbeit"}');
  write('0000000001_1/@origin/meta.json', '{"origin:url":"https://jira.example/browse/DEMO-1"}');
  write('0000000001_1/1_Dscr/name.txt', 'urn:jira:issue:1:dscr');
  write('0000000001_1/1_Dscr/text.jira', 'h2. Hintergrund\nDer Server verlangt ein *Zertifikat*.\n\n* PEM\n* {{curl --cert}}\n\n||Feld||Wert||\n|Status|offen|');
  let m: any;
  try {
    const out = execFileSync('cargo', ['run', '-q', '-p', 'vdd-cli', '--', 'document', wd], { cwd: repo, env: { ...process.env, VDD_LANG: 'de' } });
    m = JSON.parse(out.toString('utf8'));
  } catch {
    t.skip('cargo not available');
    return;
  }
  if (!fs.existsSync(bundle)) {
    t.skip('editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.Element.prototype.getClientRects = () => [];
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  w.vddHost = { post: (msg: any) => sent.push(msg), onMessage: (cb: any) => (receive = cb) };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  assert.ok(m.fragments.every((f: any) => f.imported));
  const issue = m.fragments.findIndex((f: any) => f.urn === 'urn:jira:issue:1');
  const el = doc.querySelector(`#editor [data-index="${issue}"]`);
  // Read only: no editable Markdown, no structure menu; key and status in the margin.
  assert.equal(el.querySelector('[contenteditable="true"]'), null);
  assert.equal(el.querySelector('.vdd-menu-button'), null);
  assert.ok(el.textContent.includes('DEMO-1 · In Arbeit'));
  // Link to the issue opens in the browser via the host.
  (el.querySelector('.vdd-origin') as any).dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  assert.equal(sent.find((s) => s.type === 'openOrigin')?.url, 'https://jira.example/browse/DEMO-1');
  // Jira markup of the description is rendered.
  const dscr = doc.querySelector(`#editor [data-index="${m.fragments.findIndex((f: any) => f.urn === 'urn:jira:issue:1:dscr')}"] .vdd-jira`);
  assert.equal(dscr.querySelector('h4').textContent, 'Hintergrund');
  assert.equal(dscr.querySelector('strong').textContent, 'Zertifikat');
  assert.equal(dscr.querySelectorAll('li').length, 2);
  assert.equal(dscr.querySelector('code').textContent, 'curl --cert');
  assert.equal(dscr.querySelectorAll('th').length, 2);
  fs.rmSync(base, { recursive: true, force: true });
});

test('phase 4: relation chips, graph with suspect relation, matrix, coverage, impact, filters', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.Element.prototype.getClientRects = () => [];
  const i = m.fragments.findIndex((f: any) => f.alias === 'STR-001');
  const f = m.fragments[i];
  f.relationCounts = [{ rel: 'verify', incoming: 2, outgoing: 0 }];
  f.incomingLinks = [
    { kind: 'relation', rel: 'verify', fromUrn: 'urn:uuid:a', fromName: 'Test A', fromAliasPath: 'T/A', fromDir: '/t/a', file: 'relations.list', line: 0, sameArticle: false, fromKind: 'text', fromType: 'testcase', fromDocument: 'VDDTest' },
    { kind: 'text', rel: null, fromUrn: 'urn:uuid:b', fromName: 'Kapitel B', fromAliasPath: 'M/B', fromDir: '/m/b', file: 'text.md', line: 3, sameArticle: false, fromKind: 'section', fromType: null, fromDocument: 'VDDMan' },
  ];
  f.incoming = 2;
  const node = (name: string, dir: string, urn: string) => ({ urn, name, aliasPath: name, document: 'VDDReq', kind: 'text', metaType: 'requirement', shortName: null, dir });
  const other = m.fragments.find((x: any) => x.alias === 'STR-002');
  const graph = {
    nodes: [node(f.name, f.dir, f.urn), node('Test A', '/t/a', 'urn:uuid:a'), node(other.name, other.dir, other.urn)],
    levels: [0, -1, 1],
    edges: [
      { from: 1, to: 0, rel: 'verify', kind: 'relation', file: 'relations.list', line: 0, suspect: true, pinnedRev: 'a', currentRev: 'b' },
      { from: 0, to: 2, rel: 'refine', kind: 'relation', file: 'relations.list', line: 1, suspect: false, pinnedRev: null, currentRev: null },
    ],
    truncated: false,
  };
  const facets = { rels: ['refine', 'verify'], kinds: ['section', 'text'], types: ['requirement', 'testcase'], documents: ['VDDMan', 'VDDReq'], views: [] };
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  w.vddHost = {
    post: (msg: any) => {
      sent.push(msg);
      const reply = (result: any) => setTimeout(() => receive({ type: 'response', id: msg.id, result }), 0);
      if (msg.type !== 'rpc' && msg.type !== 'execute') return;
      if (msg.type === 'execute') return reply(true);
      const results: Record<string, any> = {
        'vdd/traceFacets': facets,
        'vdd/traceGraph': graph,
        'vdd/planConfirmRelation': { edits: [], renames: [], creates: [], deletes: [], lineage: [], lineageFile: null, focus: null },
        'vdd/traceMatrix': { rows: [graph.nodes[0], graph.nodes[2]], cols: [graph.nodes[1]], cells: [{ row: 0, col: 0, rels: ['←verify'], suspect: true }], uncoveredRows: [1], uncoveredCols: [] },
        'vdd/traceCoverage': [graph.nodes[2]],
        'vdd/traceImpact': [{ node: graph.nodes[1], depth: 1, rel: 'verify', via: graph.nodes[0], suspect: true }],
        'vdd/searchFragments': [],
        'vdd/relationTypes': ['refine', 'verify', 'implement'],
        'vdd/planAddRelation': { edits: [], renames: [], creates: [], deletes: [], lineage: [], lineageFile: null, focus: null },
        'vdd/planEditRelation': { edits: [], renames: [], creates: [], deletes: [], lineage: [], lineageFile: null, focus: null },
        'vdd/planGraphDiagram': { edits: [], renames: [], creates: [], deletes: [], lineage: [], lineageFile: null, focus: null },
        'vdd/traceDiff': {
          base: 'main',
          added: [{ from: graph.nodes[1], to: graph.nodes[0], rel: 'verify', file: 'relations.list', line: 0, targetChanged: false, suspect: false, gone: false }],
          removed: [{ from: { ...graph.nodes[2], dir: '' }, to: graph.nodes[0], rel: 'see', file: 'text.md', line: 2, targetChanged: false, suspect: false, gone: true }],
          check: [{ from: graph.nodes[0], to: graph.nodes[2], rel: 'refine', file: 'relations.list', line: 1, targetChanged: true, suspect: false, gone: false }],
          newRoots: [],
        },
      };
      reply(results[msg.method] ?? null);
    },
    onMessage: (cb: any) => (receive = cb),
  };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  const click = (e: any) => e.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const settle = () => sleep(20);
  const rpcs = (method: string) => sent.filter((s) => s.type === 'rpc' && s.method === method);

  // Relation counts at the element (TRC-007) open the filtered graph.
  const chip = doc.querySelector(`#editor [data-index="${i}"] .vdd-rel-chip`);
  assert.equal(chip.textContent, 'verify ←2');
  click(chip);
  await settle();
  assert.deepEqual([...rpcs('vdd/traceGraph')[0].params.filter.rels], ['verify']);
  const svg = doc.querySelector('.vdd-graph');
  assert.equal(svg.querySelectorAll('.vdd-node').length, 3);
  // Only the graph scrolls; title, filters and buttons stay visible (EDT-020).
  const scrolling = Array.from(doc.querySelectorAll('.vdd-dialog .vdd-dialog-scroll')) as any[];
  assert.equal(scrolling.length, 1);
  assert.ok(scrolling[0].classList.contains('vdd-graph-area'));
  assert.ok(!scrolling[0].querySelector('.vdd-buttons'));
  // Incoming left of the start, outgoing right (layered layout).
  const x = (k: number) => Number(svg.querySelector(`.vdd-node[data-index="${k}"]`).getAttribute('transform').match(/translate\((\d+)/)[1]);
  assert.ok(x(1) < x(0) && x(0) < x(2));
  // Suspect relation: marked and confirmed with a click (TRC-003).
  const suspect = svg.querySelector('.vdd-edge.vdd-suspect');
  assert.ok(suspect.textContent.includes('⚠ verify'));
  click(suspect);
  // A click on a relation opens its actions (TRC-008).
  const menuItem = (start: string) => Array.from(doc.querySelectorAll('.vdd-menu button')).find((b: any) => b.textContent.startsWith(start)) as any;
  assert.ok(menuItem('Zur Quelle') && menuItem('Relationstyp ändern') && menuItem('Ziel ändern') && menuItem('Relation entfernen'));
  click(menuItem('Bestätigen'));
  await settle();
  assert.equal(rpcs('vdd/planConfirmRelation')[0].params.file, 'relations.list');
  assert.ok(sent.some((s) => s.type === 'execute'));
  // Depth and direction controls re-query.
  const depth = doc.querySelector('[data-control="depth"]');
  depth.value = '4';
  depth.dispatchEvent(new w.Event('change'));
  await settle();
  assert.equal(rpcs('vdd/traceGraph').at(-1).params.depth, 4);
  // Filter by type (REF-012).
  const type = doc.querySelector('.vdd-trace-filter [data-filter="types"]');
  type.value = 'requirement';
  type.dispatchEvent(new w.Event('change'));
  await settle();
  assert.deepEqual([...rpcs('vdd/traceGraph').at(-1).params.filter.types], ['requirement']);
  // Editing by dragging (TRC-008): node 2 onto node 1 → relation type → new relation.
  const graphEl = () => doc.querySelector('.vdd-graph');
  const mouse = (el: any, type: string, x: number) => el.dispatchEvent(new w.MouseEvent(type, { bubbles: true, button: 0, clientX: x, clientY: x }));
  const nodeEl = (k: number) => graphEl().querySelector(`.vdd-node[data-index="${k}"]`);
  mouse(nodeEl(2), 'mousedown', 0);
  mouse(nodeEl(1), 'mousemove', 40);
  assert.ok(graphEl().querySelector('.vdd-drag-line'), 'drag line shown');
  mouse(nodeEl(1), 'mouseup', 40);
  assert.ok(!graphEl().querySelector('.vdd-drag-line'));
  await settle();
  click(menuItem('implement'));
  await settle();
  const added = rpcs('vdd/planAddRelation')[0].params;
  assert.equal(added.dir, other.dir);
  assert.equal(added.urn, 'urn:uuid:a');
  assert.equal(added.rel, 'implement');
  // Drag the refine arrow (0 → 2) onto node 1: new target.
  await settle();
  const refine = graphEl().querySelector('.vdd-edge[data-rel="refine"]');
  mouse(refine, 'mousedown', 0);
  mouse(nodeEl(1), 'mousemove', 40);
  mouse(nodeEl(1), 'mouseup', 40);
  await settle();
  const retarget = rpcs('vdd/planEditRelation')[0].params;
  assert.equal(retarget.change.action, 'retarget');
  assert.equal(retarget.change.urn, 'urn:uuid:a');
  assert.equal(retarget.urn, other.urn);
  // Change the type via the menu, then remove after confirmation.
  await settle();
  click(graphEl().querySelector('.vdd-edge[data-rel="refine"]'));
  click(menuItem('Relationstyp ändern'));
  await settle();
  click(menuItem('verify'));
  await settle();
  assert.equal(rpcs('vdd/planEditRelation')[1].params.change.rel, 'verify');
  await settle();
  click(graphEl().querySelector('.vdd-edge[data-rel="refine"]'));
  click(menuItem('Relation entfernen'));
  click(Array.from(doc.querySelectorAll('.vdd-overlay button')).find((b: any) => b.textContent === 'Entfernen'));
  await settle();
  assert.equal(rpcs('vdd/planEditRelation')[2].params.change.action, 'remove');

  // The graph as PlantUML fragment in the document (TRC-009).
  await settle();
  click(doc.querySelector('[data-action="insert-diagram"]'));
  await settle();
  const promptOk = Array.from(doc.querySelectorAll('.vdd-overlay button')).find((b: any) => b.textContent === 'OK') as any;
  click(promptOk);
  await settle();
  const diagram = rpcs('vdd/planGraphDiagram')[0].params;
  assert.equal(diagram.anchor, f.dir);
  assert.equal(diagram.graph.dir, f.dir);
  assert.equal(diagram.caption, `Relationen von ${f.name}`);
  assert.ok(!doc.querySelector('.vdd-graph'), 'graph dialog closed after inserting');

  // Traceability diff against a Git state (TRC-010).
  click(doc.querySelector('[data-tool="trace"]'));
  click(menuItem('Traceability-Diff'));
  await settle();
  assert.equal(rpcs('vdd/traceDiff')[0].params.rev, '', 'empty: default branch of the server');
  assert.equal((doc.querySelector('[data-control="rev"]') as any).value, 'main', 'base shown');
  const diffText = doc.querySelector('.vdd-trace-diff').textContent;
  assert.ok(diffText.includes('1 neu, 1 entfernt, 1 zu prüfen'), diffText);
  assert.ok(diffText.includes('Ziel geändert') && diffText.includes('Element entfernt'));
  assert.ok((doc.querySelector('.vdd-diff-removed') as any).disabled, 'removed element: no jump');
  const revInput = doc.querySelector('[data-control="rev"]') as any;
  revInput.value = 'v1.0';
  click(doc.querySelector('[data-action="compare"]'));
  await settle();
  assert.equal(rpcs('vdd/traceDiff').at(-1).params.rev, 'v1.0');
  doc.querySelector('.vdd-overlay')?.remove();

  // Click on a node of another document opens it.
  click(chip);
  await settle();
  click(nodeEl(1));
  assert.ok(sent.some((s) => s.type === 'openFragment' && s.dir === '/t/a'));

  // Toolbar: traceability menu → matrix (TRC-002) with uncovered rows highlighted.
  click(doc.querySelector('[data-tool="trace"]'));
  click(Array.from(doc.querySelectorAll('.vdd-menu button')).find((b: any) => b.textContent.startsWith('Trace-Matrix')));
  await settle();
  const table = doc.querySelector('.vdd-matrix');
  assert.equal(table.querySelectorAll('td.vdd-hit.vdd-suspect').length, 1);
  assert.equal(table.querySelectorAll('th.vdd-uncovered').length, 1);
  assert.deepEqual([...rpcs('vdd/traceMatrix')[0].params.rows.filter.documents], [m.alias]);
  doc.querySelector('.vdd-overlay')?.remove();

  // Coverage (TRC-005) and impact (TRC-004) from the menus.
  click(doc.querySelector('[data-tool="trace"]'));
  click(Array.from(doc.querySelectorAll('.vdd-menu button')).find((b: any) => b.textContent.startsWith('Abdeckung')));
  await settle();
  assert.ok(doc.querySelector('.vdd-overlay').textContent.includes('1 Elemente ganz ohne Relation'));
  doc.querySelector('.vdd-overlay')?.remove();

  // Backlinks with filter (REF-012).
  click(doc.querySelector(`#editor [data-index="${i}"] .vdd-incoming`));
  click(Array.from(doc.querySelectorAll('.vdd-menu button')).find((b: any) => b.textContent.startsWith('Filtern')));
  await settle();
  const rel = doc.querySelector('.vdd-overlay [data-filter="rels"]');
  rel.value = 'verify';
  rel.dispatchEvent(new w.Event('change'));
  const dialog = doc.querySelector('.vdd-overlay');
  assert.ok(dialog.textContent.includes('1 von 2'), dialog.textContent);
  assert.ok(dialog.textContent.includes('Test A') && !dialog.textContent.includes('Kapitel B'));
});

test('unify names of a document (STR-013)', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.Element.prototype.getClientRects = () => [];
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  const plan = { edits: [], renames: [['/d/Spec/30_Mysupersection', '/d/Spec/30_Mysprsctn']], creates: [], deletes: [], lineage: [], lineageFile: null, focus: null };
  w.vddHost = {
    post: (msg: any) => {
      sent.push(msg);
      const reply = (result: any) => setTimeout(() => receive({ type: 'response', id: msg.id, result }), 0);
      if (msg.type === 'rpc' && msg.method === 'vdd/planRestyle') reply({ plan, style: 'short' });
      else if (msg.type === 'rpc') reply(null);
      if (msg.type === 'execute') reply(true);
    },
    onMessage: (cb: any) => (receive = cb),
  };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  const click = (e: any) => e.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const byText = (sel: string, text: string) => Array.from(doc.querySelectorAll(sel)).find((b: any) => b.textContent.startsWith(text)) as any;

  click(doc.querySelector('[data-tool="document"]'));
  click(byText('.vdd-menu button', 'Namen vereinheitlichen'));
  click(byText('.vdd-overlay button', 'DocDir-Kurzformen'));
  await sleep(20);
  const req = sent.find((s) => s.type === 'rpc' && s.method === 'vdd/planRestyle');
  assert.equal(req.params.style, 'short');
  // Confirmation lists the renames; then the plan runs (git mv in the host).
  assert.ok(doc.querySelector('.vdd-confirm-text').textContent.includes('30_Mysupersection → 30_Mysprsctn'));
  click(byText('.vdd-overlay button', 'Umbenennen'));
  await sleep(20);
  assert.ok(sent.some((s) => s.type === 'execute' && s.plan.renames.length === 1));
});

test('hovering a link shows a tip and leaves the document unchanged', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.Element.prototype.getClientRects = () => [];
  let receive: (msg: any) => void = () => {};
  const sent: any[] = [];
  w.vddHost = { post: (msg: any) => sent.push(msg), onMessage: (cb: any) => (receive = cb) };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  const view = w.vddView;
  const before = JSON.stringify(view.state.doc.toJSON());
  // Links in the text (the reference list below a paragraph is not editable).
  const links = (Array.from(doc.querySelectorAll('#editor .vdd-link, #editor .vdd-autoref')) as any[]).filter((l) => !l.closest('.vdd-refdefs'));
  assert.ok(links.length > 3);
  for (const l of links.slice(0, 10)) {
    l.dispatchEvent(new w.MouseEvent('mouseover', { bubbles: true }));
    await sleep(5);
    // Nothing is written into the editable DOM.
    assert.equal(l.getAttribute('title'), null);
    assert.ok(doc.querySelector('.vdd-link-tip')?.textContent.includes('Strg+Klick'));
    l.dispatchEvent(new w.MouseEvent('mouseout', { bubbles: true }));
  }
  await sleep(20);
  assert.equal(doc.querySelector('.vdd-link-tip'), null);
  assert.equal(JSON.stringify(view.state.doc.toJSON()), before, 'hover must not change the document');
  assert.ok(!sent.some((s) => s.type === 'save'), 'nothing saved');
});

test('keyboard shortcuts: defaults, own keys, overview (EDT-019)', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.Element.prototype.getClientRects = () => [];
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  w.vddHost = {
    post: (msg: any) => {
      sent.push(msg);
      if (msg.type === 'rpc') setTimeout(() => receive({ type: 'response', id: msg.id, result: null }), 0);
    },
    onMessage: (cb: any) => (receive = cb),
  };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  // Own key for the preview, the default Alt+P removed by moving it.
  receive({ type: 'load', model: m, lang: 'de', keybindings: { preview: 'Ctrl+Shift+P', 'insert.textAfter': '' } });
  const doc = w.document;
  const key = (init: any) => doc.body.dispatchEvent(new w.KeyboardEvent('keydown', { bubbles: true, ...init }));
  const tool = (id: string) => doc.querySelector(`[data-tool="${id}"]`);
  // The preview is in the document menu; its entry shows the own key.
  tool('document').dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const previewItem = (Array.from(doc.querySelectorAll('.vdd-menu button')) as any[]).find((b) => b.textContent.startsWith('Vorschau'));
  assert.ok(previewItem.textContent.endsWith('Strg+Umschalt+P'), previewItem.textContent);
  doc.body.dispatchEvent(new w.KeyboardEvent('keydown', { bubbles: true, key: 'Escape', code: 'Escape' }));
  key({ key: 'p', code: 'KeyP', altKey: true });
  assert.equal(doc.querySelector('.vdd-preview'), null, 'Alt+P no longer opens the preview');
  key({ key: 'P', code: 'KeyP', ctrlKey: true, shiftKey: true });
  assert.ok(doc.querySelector('.vdd-preview'), 'own key opens it');
  doc.querySelector('.vdd-overlay')?.remove();
  // Global keys also work inside the text, although ProseMirror's base
  // keymap binds Mod-Enter itself.
  const pm = doc.querySelector('.ProseMirror');
  const ev = new w.KeyboardEvent('keydown', { key: 'Enter', code: 'Enter', ctrlKey: true, shiftKey: true, bubbles: true, cancelable: true });
  pm.dispatchEvent(ev);
  await new Promise((r) => setTimeout(r, 10));
  assert.ok(ev.defaultPrevented, 'handled in the text');
  assert.ok(doc.querySelector('.vdd-overlay')?.textContent.includes('Neuer Abschnitt'), 'Ctrl+Shift+Enter in the text asks for the new section');
  doc.querySelector('.vdd-overlay')?.remove();

  // Overview (Alt+K) shows effective keys and marks own ones; "Anpassen" opens the setting.
  key({ key: 'k', code: 'KeyK', altKey: true });
  const overview = doc.querySelector('.vdd-keys');
  assert.ok(overview.textContent.includes('Strg+Umschalt+P'));
  assert.ok(overview.textContent.includes('(eigene)'));
  (Array.from(doc.querySelectorAll('.vdd-overlay button')) as any[]).find((b) => b.textContent.startsWith('Anpassen')).dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  assert.ok(sent.some((s) => s.type === 'customizeKeys'));

  // Changed setting at runtime: the toolbar shows the new key.
  receive({ type: 'keybindings', map: { 'mark.bold': 'Alt+V' } });
  assert.ok(tool('bold').title.endsWith('(Alt+V)'), tool('bold').title);
  // Alt+I opens the insert menu.
  key({ key: 'i', code: 'KeyI', altKey: true });
  assert.ok(doc.querySelector('.vdd-menu')?.textContent.includes('Unterabschnitt darin'));
});

test('code locations referencing a fragment (TRC-006)', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.Element.prototype.getClientRects = () => [];
  const i = m.fragments.findIndex((f: any) => f.alias === 'STR-001');
  m.fragments[i].codeRefs = [{ path: '/repo/src/export.rs', line: 4, rel: 'implement', text: '// dd:urn:uuid:x?rel=implement' }];
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  w.vddHost = { post: (msg: any) => sent.push(msg), onMessage: (cb: any) => (receive = cb) };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  const chip = doc.querySelector(`#editor [data-index="${i}"] .vdd-code-refs`);
  assert.equal(chip.textContent, '</> 1');
  chip.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const entry = doc.querySelector('.vdd-menu button');
  assert.ok(entry.textContent.startsWith('export.rs:5'));
  entry.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const open = sent.find((s) => s.type === 'openFile');
  assert.equal(open.dir, '/repo/src');
  assert.equal(open.file, 'export.rs');
  assert.equal(open.line, 4);
});

test('comment navigation and comment list (EDT-018)', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.Element.prototype.getClientRects = () => [];
  const ann = (text: string, severity: string | null) => ({ dirName: '@c', dir: '/x/@c', itemLevel: false, file: 'text.md', text, severity });
  for (const f of m.fragments) f.annotations = [];
  const a = m.fragments.findIndex((f: any) => f.alias === 'STR-001');
  const b = m.fragments.findIndex((f: any) => f.alias === 'STR-007');
  m.fragments[a].annotations = [{ ...ann('Bitte prüfen', null), author: 'Kim', date: '2026-12-24T09:14:40Z' }];
  m.fragments[b].annotations = [ann('Link kaputt', 'err'), ann('Hinweis', 'warning')];
  let receive: (msg: any) => void = () => {};
  w.vddHost = { post: () => {}, onMessage: (cb: any) => (receive = cb) };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  const view = w.vddView;
  const current = () => view.state.doc.resolve(view.state.selection.from).index(0);
  const key = (init: any) => doc.body.dispatchEvent(new w.KeyboardEvent('keydown', { bubbles: true, ...init }));

  // List in the navigation pane, filterable by severity.
  const entries = () => Array.from(doc.querySelectorAll('.vdd-comment-entry')) as any[];
  assert.equal(entries().length, 3);
  // Author and time; comments without them stay as they are (EDT-011).
  assert.match(entries()[0].querySelector('.vdd-comment-info').textContent, /^Kim · 2[34]\.12\.2026, \d\d:\d\d$/);
  assert.equal(entries()[1].querySelector('.vdd-comment-info'), null);
  assert.ok(entries()[1].classList.contains('vdd-sev-error'));
  assert.ok(entries()[1].textContent.includes('Link kaputt'));
  const filter = doc.querySelector('.vdd-comments-filter');
  filter.value = 'error';
  filter.dispatchEvent(new w.Event('change'));
  assert.equal(entries().length, 1);
  entries()[0].dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  assert.equal(current(), b, 'click jumps to the fragment');

  // F8 / Shift+F8 walk through the fragments with comments, wrapping around.
  key({ key: 'F8', code: 'F8' });
  assert.equal(current(), a, 'after the last comes the first');
  assert.ok(doc.querySelector('.vdd-toast')?.textContent.includes('1/2'));
  key({ key: 'F8', code: 'F8' });
  assert.equal(current(), b);
  key({ key: 'F8', code: 'F8', shiftKey: true });
  assert.equal(current(), a);

  // Toolbar menu.
  doc.querySelector('[data-tool="comments"]').dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const items = Array.from(doc.querySelectorAll('.vdd-menu button')) as any[];
  assert.ok(items[0].textContent.startsWith('Nächster Kommentar') && items[0].textContent.endsWith('F8'), items[0].textContent);
  assert.ok(items[1].textContent.startsWith('Vorheriger Kommentar') && items[1].textContent.endsWith('Umschalt+F8'), items[1].textContent);
  assert.ok(doc.querySelectorAll('.vdd-toolbar [data-tool]').length <= 17, 'toolbar stays compact (EDT-020)');
});

test('margin clicks keep the cursor; build pre-check registers a copied document (STR-007, STR-017)', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.Element.prototype.getClientRects = () => [];
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  const plan = { edits: [], renames: [], creates: [], deletes: [], lineage: [], lineageFile: null, focus: null };
  w.vddHost = {
    post: (msg: any) => {
      sent.push(msg);
      const reply = (result: any) => setTimeout(() => receive({ type: 'response', id: msg.id, result }), 0);
      if (msg.type === 'rpc') reply(msg.method === 'vdd/planRegisterDocument' ? plan : null);
      if (msg.type === 'execute') reply(true);
    },
    onMessage: (cb: any) => (receive = cb),
  };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: { ...m, unregistered: true }, lang: 'de' });
  const doc = w.document;

  // ProseMirror must ignore clicks on the ⋯ button in the margin: it would
  // put the cursor at the start of the fragment ("Split here" broke).
  const button = doc.querySelector('.vdd-fragment .vdd-menu-button');
  const down = new w.MouseEvent('mousedown', { bubbles: true, cancelable: true });
  button.dispatchEvent(down);
  assert.ok(down.defaultPrevented, 'mousedown on margin buttons keeps focus and cursor');

  // Building an unregistered document asks first, registers, then builds.
  const open = () => doc.querySelector('[data-tool="build"]').dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const pdf = () => (Array.from(doc.querySelectorAll('.vdd-menu button')) as any[]).find((b) => b.textContent.startsWith('PDF'));
  open();
  pdf().click();
  await sleep(20);
  const overlay = doc.querySelector('.vdd-overlay');
  assert.ok(overlay?.textContent.includes('nicht in der flake.nix'), overlay?.textContent);
  assert.ok(!sent.some((s) => s.type === 'build'), 'no build before the answer');
  (Array.from(overlay.querySelectorAll('button')) as any[]).find((b) => b.textContent === 'Abbrechen').click();
  await sleep(20);
  assert.ok(!sent.some((s) => s.type === 'build' || s.method === 'vdd/planRegisterDocument'), 'cancel: neither registered nor built');

  open();
  pdf().click();
  await sleep(20);
  (Array.from(doc.querySelectorAll('.vdd-overlay button')) as any[]).find((b) => b.textContent === 'Eintragen und bauen').click();
  await sleep(50);
  assert.ok(sent.some((s) => s.type === 'rpc' && s.method === 'vdd/planRegisterDocument'));
  const exec = sent.findIndex((s) => s.type === 'execute');
  const build = sent.findIndex((s) => s.type === 'build');
  assert.ok(exec >= 0 && build > exec, 'registered first, then built');
  assert.equal(sent[build].stage, 'pdf');
});

test('bulleted and numbered lists: toolbar, shortcut state, typing "- " (EDT-021)', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.Element.prototype.getClientRects = () => [];
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  w.vddHost = { post: (msg: any) => sent.push(msg), onMessage: (cb: any) => (receive = cb) };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  // A fragment with three paragraphs.
  const idx = m.fragments.findIndex((f: any) => f.alias === 'STR-001');
  m.fragments[idx].source = 'Eins.\n\nZwei.\n\nDrei.\n';
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  const view = w.vddView;
  let start = 0;
  for (let i = 0; i < idx; i++) start += view.state.doc.child(i).nodeSize;
  const frag = () => view.state.doc.child(idx);
  const TextSelection = view.state.selection.constructor;
  const select = (from: number, to = from) => view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, from, to)));
  const tool = (id: string) => doc.querySelector(`[data-tool="${id}"]`);
  const click = (e: any) => e.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const saved = async () => {
    await sleep(700);
    const s = sent.filter((x) => x.type === 'save' && x.dir.endsWith('STR-001!')).pop();
    return s?.text;
  };
  assert.ok(tool('bullets') && tool('numbers'), 'two list buttons');
  assert.ok(!tool('preview'), 'preview moved to the document menu');
  assert.ok(doc.querySelectorAll('.vdd-toolbar [data-tool]').length <= 17);

  // Paragraphs "Zwei" and "Drei" become a bulleted list.
  const p2 = start + 1 + frag().child(0).nodeSize + 1;
  select(p2 + 1, start + 1 + frag().child(0).nodeSize + frag().child(1).nodeSize + frag().child(2).nodeSize - 2);
  click(tool('bullets'));
  assert.equal(frag().child(1).type.name, 'bullet_list');
  assert.ok(tool('bullets').classList.contains('vdd-on'), 'button shows the list');
  assert.equal(await saved(), 'Eins.\n\n- Zwei.\n- Drei.\n');

  // Other kind: the list becomes numbered.
  click(tool('numbers'));
  assert.equal(frag().child(1).type.name, 'ordered_list');
  assert.equal(await saved(), 'Eins.\n\n1. Zwei.\n2. Drei.\n');

  // Same kind again: the selected items are paragraphs again.
  click(tool('numbers'));
  assert.equal(frag().childCount, 3);
  assert.equal(await saved(), 'Eins.\n\nZwei.\n\nDrei.\n');

  // Typing "- " at the start of a paragraph starts a list.
  const type = (text: string) => {
    const { from, to } = view.state.selection;
    if (!view.someProp('handleTextInput', (f: any) => f(view, from, to, text))) view.dispatch(view.state.tr.insertText(text, from, to));
  };
  select(start + 2);
  type('-');
  type(' ');
  assert.equal(frag().child(0).type.name, 'bullet_list');
  assert.equal(await saved(), '- Eins.\n\nZwei.\n\nDrei.\n');
  // "1. " numbers.
  const p3 = start + 1 + frag().child(0).nodeSize + frag().child(1).nodeSize + 1;
  select(p3);
  type('1');
  type('.');
  type(' ');
  assert.equal(frag().child(2).type.name, 'ordered_list');
  assert.equal(await saved(), '- Eins.\n\nZwei.\n\n1. Drei.\n');
});

test('sort prefixes: ask once whether to widen, remember the answer (STR-002)', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 });
  w.Element.prototype.getClientRects = () => [];
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  const renames = [['/d/10_A', '/d/010_A'], ['/d/90_B', '/d/090_B']];
  let forced = false;
  const copyPlan = () => ({
    edits: [],
    renames: forced ? renames : [],
    creates: [{ path: forced ? '/d/100_B2/name.txt' : '/d/95_B2/name.txt' }],
    deletes: [],
    focus: forced ? '/d/100_B2' : '/d/95_B2',
    prefixChoice: { level: '/d', gap: forced ? null : '/d/95_B2', widened: '/d/100_B2', renames },
  });
  w.vddHost = {
    post: (msg: any) => {
      sent.push(msg);
      const reply = (result: any) => setTimeout(() => receive({ type: 'response', id: msg.id, result }), 0);
      if (msg.type === 'rpc' && msg.method === 'vdd/planCopy') reply(copyPlan());
      else if (msg.type === 'rpc' && msg.method === 'vdd/planWidened') reply({ ...msg.params, prefixChoice: undefined, focus: '/d/100_B2', renames });
      else if (msg.type === 'rpc') reply(null);
      if (msg.type === 'execute') reply(true);
    },
    onMessage: (cb: any) => (receive = cb),
  };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  // Duplicate a fragment (Mod+D) – the plan reports the prefix choice.
  const idx = m.fragments.findIndex((f: any) => f.alias === 'STR-001');
  const duplicate = () => {
    doc.querySelector(`[data-index="${idx}"] .vdd-menu-button`).dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
    const items = () => Array.from(doc.querySelectorAll('.vdd-menu button')) as any[];
    items().find((b) => b.textContent.startsWith('Anordnen')).click();
    items().find((b) => b.textContent.startsWith('Duplizieren')).click();
  };
  const executed = () => sent.filter((s) => s.type === 'execute');
  const overlayButton = (label: string) => (Array.from(doc.querySelectorAll('.vdd-overlay button')) as any[]).find((b) => b.textContent.startsWith(label));

  // First time: asked; "use 95_B2" without remembering.
  duplicate();
  await sleep(20);
  assert.ok(doc.querySelector('.vdd-overlay')?.textContent.includes('010_A'), doc.querySelector('.vdd-overlay')?.textContent);
  overlayButton('95_B2 verwenden').click();
  await sleep(20);
  assert.equal(executed().length, 1);
  assert.equal(executed()[0].plan.focus, '/d/95_B2');
  assert.equal(executed()[0].plan.prefixChoice, undefined);

  // Asked again; "rename all", remembered.
  duplicate();
  await sleep(20);
  doc.querySelector('.vdd-overlay input[type=checkbox]').checked = true;
  overlayButton('Alle umbenennen').click();
  await sleep(30);
  assert.ok(sent.some((s) => s.method === 'vdd/planWidened'));
  assert.equal(executed().length, 2);
  assert.equal(executed()[1].plan.focus, '/d/100_B2');

  // Remembered: no question, widened directly.
  const widenCalls = sent.filter((s) => s.method === 'vdd/planWidened').length;
  duplicate();
  await sleep(30);
  assert.equal(doc.querySelector('.vdd-overlay'), null, 'no question');
  assert.equal(sent.filter((s) => s.method === 'vdd/planWidened').length, widenCalls + 1);
  assert.equal(executed().length, 3);

  // No room left: the renames are always confirmed; cancel runs nothing.
  forced = true;
  duplicate();
  await sleep(20);
  assert.ok(doc.querySelector('.vdd-overlay')?.textContent.includes('kein Sortierpräfix mehr frei'));
  overlayButton('Abbrechen').click();
  await sleep(20);
  assert.equal(executed().length, 3);
});

/** Editor with Markdown fragments `sources`; `links` per fragment. */
function smallEditor(sources: string[], links: any[][] = []) {
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.document.getSelection = w.document.getSelection ?? (() => null);
  w.Element.prototype.scrollIntoView = () => {};
  w.ClipboardEvent = w.ClipboardEvent ?? w.Event;
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ left: 0, right: 0, top: 0, bottom: 0 });
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  w.vddHost = { post: (msg: any) => sent.push(msg), onMessage: (cb: any) => (receive = cb) };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  const fragments = sources.map((source, i) => ({
    urn: `urn:uuid:0000000${i}`, dir: `/d/${i}`, relPath: i ? `${i}` : '', aliasPath: `D/${i}`, alias: `${i}`, name: `F${i}`, kind: i ? 'text' : 'document', depth: i ? 1 : 0,
    content: { kind: 'markdown' }, contentFile: 'text.md', source, links: links[i] ?? [], incomingLinks: [], incoming: 0, codeRefs: [], annotations: [], views: [], classes: [], relations: [], placeholders: [], meta: {}, number: null,
  }));
  receive({ type: 'load', model: { urn: null, alias: 'D', name: 'D', dir: '/d', fragments }, lang: 'de' });
  const start = (i: number) => {
    let pos = 0;
    for (let k = 0; k < i; k++) pos += w.vddView.state.doc.child(k).nodeSize;
    return pos;
  };
  const select = (a: number, b: number) => {
    const T = w.vddView.state.selection.constructor;
    w.vddView.dispatch(w.vddView.state.tr.setSelection(T.create(w.vddView.state.doc, a, b)));
  };
  /** Selects from the first to the last text position of block `block` … `to` in fragment `i`. */
  const selectBlocks = (i: number, block: number, to = block) => {
    const f = w.vddView.state.doc.child(i);
    let a = start(i) + 1;
    for (let k = 0; k < block; k++) a += f.child(k).nodeSize;
    let b = a;
    for (let k = block; k <= to; k++) b += f.child(k).nodeSize;
    const R = w.vddView.state.doc;
    const T = w.vddView.state.selection.constructor;
    select(T.near(R.resolve(a), 1).from, T.near(R.resolve(b), -1).to);
  };
  const copy = (): string => w.vddView.serializeForClipboard(w.vddView.state.selection.content()).dom.innerHTML;
  const saved = async (i: number): Promise<string> => {
    await sleep(650);
    return sent.filter((s) => s.type === 'save' && s.dir === `/d/${i}`).pop()?.text;
  };
  return { w, sent, receive, select, selectBlocks, copy, saved, start };
}

const docLink = (label: string, urn: string, targetName: string) => ({ kind: 'text', label, raw: `dd:${urn}`, targetUrn: urn, resolved: true, targetName, targetLabel: null, rel: null });

test('copy and paste keeps formatting and link definitions (EDT-022)', async () => {
  const u1 = 'urn:uuid:11111111-1111-4111-8111-111111111111';
  const u2 = 'urn:uuid:22222222-2222-4222-8222-222222222222';
  const e = smallEditor(
    [
      '# D\n',
      `Ein **fettes** __Wort__, \`code\` und [Text][Ref] sowie [][Ref].\n\n1. eins\n2. zwei ~~weg~~\n\n~~~sh\na\n  b\n~~~\n\n[Ref]: dd:${u1}\n`,
      `Ziel\n\n[Ref]: dd:${u2}\n`,
      'Leer\n',
    ],
    [[], [docLink('Ref', u1, 'Eins')], [docLink('Ref', u2, 'Zwei')], []],
  );
  e.selectBlocks(1, 0, 2);
  const html = e.copy();
  assert.ok(html.includes('Eins'), 'speaking name for other programs');
  // Into a fragment without the label.
  e.selectBlocks(3, 0);
  e.w.vddView.pasteHTML(html);
  assert.equal(await e.saved(3), `Ein **fettes** __Wort__, \`code\` und [Text][Ref] sowie [][Ref].\n\n1. eins\n2. zwei ~~weg~~\n\n~~~sh\na\n  b\n~~~\n\n[Ref]: dd:${u1}\n`);
  assert.equal(e.w.document.querySelector('[data-index="3"] .vdd-autoref').textContent, 'Eins');
  // The label means another target there: the pasted links get a new one.
  e.selectBlocks(1, 0);
  const para = e.copy();
  e.selectBlocks(2, 0);
  e.w.vddView.pasteHTML(para);
  assert.equal(await e.saved(2), `Ein **fettes** __Wort__, \`code\` und [Text][Ref2] sowie [][Ref2].\n\n[Ref]: dd:${u2}\n[Ref2]: dd:${u1}\n`);
});

test('paste from other programs is reduced to Markdown (EDT-022)', async () => {
  const e = smallEditor(['# D\n', 'Alt\n']);
  e.selectBlocks(1, 0);
  e.w.vddView.pasteHTML('<p>Ein <b>fettes </b>Wort, <a href="https://a.b/x(1)">Link</a> <a href="javascript:x()">nein</a> <code>a`b</code></p><ul><li>eins</li><li><p><i>zwei</i></p></li></ul>');
  assert.equal(await e.saved(1), 'Ein **fettes** Wort, [Link](https://a.b/x%281%29) nein ``a`b``\n\n- eins\n- *zwei*\n');
  // Definitions with an unsafe target are not taken over.
  e.selectBlocks(1, 0);
  e.w.vddView.pasteHTML('<p>x <a class="vdd-link" data-ref="R" data-url="javascript:x()">y</a></p>');
  assert.ok(!(await e.saved(1)).includes('javascript'));
});

test('links of the preview are marked and open their target (PRV-001)', () => {
  const u = 'urn:uuid:11111111-1111-4111-8111-111111111111';
  const e = smallEditor(
    ['# D\n', `Web [Seite](https://a.b/c), intern [][In], fremd [Fremd][Out].\n\n| A | B |\n| --- | --- |\n| [Zelle](https://a.b/d) | x |\n\n> Zitat <https://a.b/e>\n\n[In]: dd:urn:uuid:00000002\n[Out]: dd:${u}\n`, 'Ziel\n'],
    [[], [docLink('In', 'urn:uuid:00000002', 'F2'), docLink('Out', u, 'Anderes')]],
  );
  const doc = e.w.document;
  doc.body.dispatchEvent(new e.w.KeyboardEvent('keydown', { bubbles: true, key: 'p', code: 'KeyP', altKey: true }));
  const page = doc.querySelector('.vdd-preview-page').shadowRoot;
  const links = Array.from(page.querySelectorAll('.vdd-preview-fragment a')) as any[];
  const by = (text: string) => links.find((a) => a.textContent === text);
  assert.ok(links.every((a) => a.hasAttribute('href')), links.map((a) => a.outerHTML).join('\n'));
  assert.equal(by('F2').getAttribute('href'), '#f2');
  const click = (a: any) => {
    const ev = new e.w.MouseEvent('click', { bubbles: true, cancelable: true, composed: true });
    a.dispatchEvent(ev);
    assert.ok(ev.defaultPrevented);
  };
  click(by('F2'));
  assert.ok(page.querySelector('#f2').classList.contains('vdd-flash'));
  for (const t of ['Seite', 'Zelle', 'https://a.b/e', 'Fremd']) click(by(t));
  assert.equal(e.sent.filter((s) => s.type === 'openOrigin').map((s) => s.url).join(' '), 'https://a.b/c https://a.b/d https://a.b/e');
  assert.equal(e.sent.find((s) => s.type === 'openUrn')?.urn, u);
  // Offline the host answers with the address to copy (ENV-006).
  e.receive({ type: 'offlineLink', url: 'https://a.b/c' });
  assert.equal(doc.querySelector('.vdd-offline-link').value, 'https://a.b/c');
});

test('object into its own fragment: dialog, links stay on the parent by default, cancel (STR-018)', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400; // room for the areas beside the text (EDT-024)
  w.Element.prototype.scrollIntoView = () => {};
  w.Range.prototype.getClientRects = () => [];
  w.Element.prototype.getClientRects = () => [];
  const idx = m.fragments.findIndex((f: any) => f.alias === 'STR-007');
  const f = m.fragments[idx];
  const table = '| A | B |\n| --- | --- |\n| 1 | 2 |';
  const uml = '```plantuml\nA -> B\n```';
  f.source = `Davor.\n\n${table}\n\nTable: Werte\n\nDazwischen.\n\n${uml}\n\nDanach.\n`;
  const target = { name: 'Teilen', aliasPath: 'VDDReq/Req/STR/STR-007', dir: f.dir, kind: 'text', urn: f.urn };
  const link = (n: number) => ({
    id: { path: `/r${n}/text.md`, byte: 0 },
    kind: 'text',
    rel: null,
    from: { name: `Quelle ${n}`, aliasPath: `VDDReq/R${n}`, dir: `/r${n}`, kind: 'text', urn: `urn:r${n}` },
    to: target,
  });
  let links = [link(1), link(2)];
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  w.vddHost = {
    post: (msg: any) => {
      sent.push(msg);
      const reply = (result: any, error?: string) => setTimeout(() => receive({ type: 'response', id: msg.id, result, error }), 0);
      if (msg.method === 'vdd/promoteInfo')
        reply({ kind: 'table', file: '', caption: 'Werte', formats: ['markdown', 'csv'], csvLosses: ['alignment'], losses: [], inPlace: false, container: false, rest: true, target, links });
      if (msg.method === 'vdd/planPromote') {
        if (msg.params.options.alias === 'schon da') return reply(null, 'Ungültiger Alias');
        const creates = ['10_Wrt/name.txt', '10_Wrt/text.csv', '20_Dzwschn/text.md'].map((p) => ({ path: `${f.dir}/${p}`, text: '' }));
        reply({ edits: [{ path: `${f.dir}/text.md` }], renames: [], creates, deletes: [], lineage: [], lineageFile: null, focus: null });
      }
      if (msg.type === 'execute') reply(true);
    },
    onMessage: (cb: any) => (receive = cb),
  };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de' });
  const doc = w.document;
  const view = w.vddView;
  const click = (e: any) => e.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const button = (sel: string, text: string) => Array.from(doc.querySelectorAll(sel)).find((b: any) => b.textContent.startsWith(text)) as any;
  const type = (sel: string, v: string, event = 'input') => {
    const e = doc.querySelector(sel);
    e.value = v;
    e.dispatchEvent(new w.Event(event, { bubbles: true }));
  };
  const calls = (method: string) => sent.filter((s) => s.method === method);
  const executed = () => sent.filter((s) => s.type === 'execute').length;
  const frag = () => doc.querySelector(`[data-index="${idx}"]`);

  // Button at the table: caption from the text, result with names, loss as CSV.
  const converts = Array.from(frag().querySelectorAll('.vdd-action')).filter((b: any) => b.textContent.startsWith('In eigenes'));
  assert.equal(converts.length, 1, 'button at the table, not at its caption');
  click(Array.from(frag().querySelectorAll('.vdd-action')).find((b: any) => b.textContent.startsWith('In eigenes')) as any);
  await sleep(30);
  const { before, object, after } = calls('vdd/promoteInfo')[0].params;
  assert.deepEqual([before, object, after], ['Davor.', table, `Table: Werte\n\nDazwischen.\n\n${uml}\n\nDanach.`]);
  assert.equal(doc.querySelector('#vdd-promote-caption').value, 'Werte');
  const result = () => Array.from(doc.querySelectorAll('.vdd-promote-result li')).map((e: any) => e.textContent);
  assert.equal(result().length, 3);
  assert.ok(result()[1].includes('10_Wrt') && result()[1].includes('text.md') && result()[2].includes('20_Dzwschn'), result().join('|'));
  assert.ok(doc.querySelector('.vdd-promote-loss').textContent.startsWith('Als CSV ginge verloren: Spaltenausrichtung'));
  type('#vdd-promote-format', 'csv', 'change');
  assert.ok(doc.querySelector('.vdd-promote-loss').textContent.startsWith('Geht verloren: Spaltenausrichtung'));

  // A name the server refuses keeps the dialog open.
  type('#vdd-promote-name', 'schon da');
  click(button('.vdd-dialog button', 'Weiter: 2 Links'));
  await sleep(30);
  assert.ok(doc.querySelector('.vdd-promote [role=alert]').textContent.includes('Ungültiger Alias'));
  type('#vdd-promote-name', '');

  // Links: the parent is preselected; cancelling here ends the conversion.
  click(button('.vdd-dialog button', 'Weiter: 2 Links'));
  await sleep(30);
  const selects = () => Array.from(doc.querySelectorAll('.vdd-impact select')) as any[];
  assert.deepEqual(selects().map((s) => s.value), ['keep', 'keep']);
  assert.ok(selects()[0].selectedOptions[0].textContent.includes('übergeordnet'));
  assert.ok(doc.querySelector('.vdd-link-target').hidden, 'search only for "Anderes Ziel"');
  click(button('.vdd-dialog button', 'Abbrechen'));
  await sleep(30);
  assert.equal(doc.querySelector('.vdd-dialog'), null);
  assert.equal(executed(), 0);

  // Shortcut at the diagram; one link goes to the new element, then preview.
  let pos = 0;
  for (let i = 0; i < idx; i++) pos += view.state.doc.child(i).nodeSize;
  const node = view.state.doc.child(idx);
  let at = pos + 1;
  for (let i = 0; node.child(i).type.name !== 'code_block'; i++) at += node.child(i).nodeSize;
  view.dispatch(view.state.tr.setSelection(view.state.selection.constructor.near(view.state.doc.resolve(at + 2))));
  view.dom.dispatchEvent(new w.KeyboardEvent('keydown', { key: 'o', code: 'KeyO', altKey: true, bubbles: true, cancelable: true }));
  await sleep(30);
  const second = calls('vdd/promoteInfo')[1].params;
  assert.equal(second.object, uml);
  assert.ok(second.before.endsWith('Dazwischen.') && second.after === 'Danach.');
  click(button('.vdd-dialog button', 'Weiter: 2 Links'));
  await sleep(30);
  selects()[1].value = 'object';
  selects()[1].dispatchEvent(new w.Event('change', { bubbles: true }));
  click(button('.vdd-dialog button', 'Vorschau'));
  await sleep(30);
  assert.equal(JSON.stringify(calls('vdd/planPromote').at(-1).params.links), JSON.stringify([{ id: links[1].id, choice: { action: 'object' } }]));
  const preview = doc.querySelector('.vdd-dialog').textContent;
  assert.ok(preview.includes('Links: 1 auf „Teilen“ belassen, 1 geändert') && preview.includes('10_Wrt/ name.txt, text.csv'), preview);
  assert.equal(executed(), 0, 'nothing runs before the preview is confirmed');
  click(button('.vdd-dialog button', 'Umwandeln'));
  await sleep(30);
  assert.equal(executed(), 1);
  assert.ok(button('.vdd-toast button', 'Rückgängig'));

  // Without links the first dialog converts directly.
  links = [];
  click(Array.from(frag().querySelectorAll('.vdd-action')).find((b: any) => b.textContent.startsWith('In eigenes')) as any);
  await sleep(30);
  click(button('.vdd-dialog button', 'Umwandeln'));
  await sleep(30);
  assert.equal(executed(), 2);

  // Two objects and the cursor in neither: nothing is guessed.
  view.dispatch(view.state.tr.setSelection(view.state.selection.constructor.near(view.state.doc.resolve(pos + 2))));
  view.dom.dispatchEvent(new w.KeyboardEvent('keydown', { key: 'o', code: 'KeyO', altKey: true, bubbles: true, cancelable: true }));
  await sleep(30);
  assert.equal(calls('vdd/promoteInfo').length, 3);

  // Same object from the Markdown source of the fragment.
  view.dom.dispatchEvent(new w.KeyboardEvent('keydown', { key: 'u', code: 'KeyU', altKey: true, bubbles: true, cancelable: true }));
  const text = view.state.doc.child(idx).textContent;
  view.dispatch(view.state.tr.setSelection(view.state.selection.constructor.near(view.state.doc.resolve(pos + 2 + text.indexOf('A -> B')))));
  view.dom.dispatchEvent(new w.KeyboardEvent('keydown', { key: 'o', code: 'KeyO', altKey: true, bubbles: true, cancelable: true }));
  await sleep(30);
  const source = calls('vdd/promoteInfo')[3].params;
  assert.deepEqual([source.before, source.object, source.after], [second.before, second.object, second.after]);
});

test('info panel follows the cursor, edits with plans; layout mode (EDT-023, EDT-024, EDT-013)', async (t) => {
  const m = model();
  if (!m || !fs.existsSync(bundle)) {
    t.skip('cargo or editor bundle not available');
    return;
  }
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = 1400;
  w.Range.prototype.getClientRects = () => [];
  w.Element.prototype.getClientRects = () => [];
  w.Element.prototype.scrollIntoView = () => {};
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  const str = m.fragments.findIndex((f: any) => f.alias === 'STR-001');
  const field = (key: string, value: unknown, values: string[] = []) => ({ key, values, pattern: key === 'date' ? '\\d{4}-\\d\\d-\\d\\d' : null, multiple: false, complex: false, doc: null, value });
  const forms = () => ({
    fields: [field('type', 'requirement'), field('shortText', 'Kurz'), field('date', '2026-01-01'), field('req:status', 'draft', ['draft', 'proposed', 'approved', 'implemented', 'verified']), field('author', null)],
    schemas: [],
    itemType: null,
    classes: [],
    metaFile: 'meta.yaml',
    views: [],
    types: [{ value: 'requirement', name: 'Anforderung', schemas: ['req'] }],
  });
  const plan = () => ({ edits: [], renames: [], creates: [], deletes: [], lineage: [], lineageFile: null, focus: m.fragments[str].dir });
  w.vddHost = {
    post: (msg: any) => {
      sent.push(msg);
      const reply = (result: any) => setTimeout(() => receive({ type: 'response', id: msg.id, result }), 0);
      if (msg.type === 'rpc') reply(msg.method === 'vdd/metaForm' ? forms() : plan());
      if (msg.type === 'execute' || msg.type === 'undo') reply(true);
    },
    onMessage: (cb: any) => (receive = cb),
  };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model: m, lang: 'de', layout: { version: 1, docks: { left: ['outline'], bottom: ['comments', 'gone'], right: ['meta'] }, size: { left: 200, right: 'x', bottom: 1 }, weight: {}, collapsed: [], hidden: [], infoOff: false } });
  const doc = w.document;
  const view = w.vddView;
  const click = (e: any) => e.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const key = (e: any, init: any) => e.dispatchEvent(new w.KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init }));
  const count = (type: string, method?: string) => sent.filter((s) => s.type === type && (!method || s.method === method)).length;
  const areas = (dock: string) => Array.from(doc.querySelectorAll(`.vdd-dock-${dock} .vdd-area`)).map((e: any) => e.dataset.area);
  const cursorTo = (index: number) => {
    let pos = 0;
    for (let i = 0; i < index; i++) pos += view.state.doc.child(i).nodeSize;
    const Sel = view.state.selection.constructor;
    view.dispatch(view.state.tr.setSelection(Sel.near(view.state.doc.resolve(pos + 2))));
  };

  // A stored layout with unknown and missing areas stays usable.
  assert.deepEqual(areas('bottom'), ['comments']);
  assert.deepEqual(areas('right'), ['meta', 'relations']);

  // The panel shows the fragment with the cursor; scrolling changes nothing.
  cursorTo(str);
  await sleep(250);
  assert.equal(doc.querySelector('.vdd-dock-right .vdd-dock-where b').textContent, 'STR-001');
  assert.equal(doc.querySelector('#vdd-info-shortText').value, 'Kurz');
  const loads = count('rpc', 'vdd/metaForm');
  w.dispatchEvent(new w.Event('scroll'));
  await sleep(200);
  assert.equal(doc.querySelector('.vdd-dock-right .vdd-dock-where b').textContent, 'STR-001');
  assert.equal(count('rpc', 'vdd/metaForm'), loads);
  assert.equal(doc.querySelector('#vdd-info-author'), null, 'unused general fields only in the dialog');

  // Text, meta, text: undo in the reverse order of the input.
  const text = () => view.state.doc.child(str).textContent;
  const original = text();
  const type = (s: string) => view.dispatch(view.state.tr.insertText(s));
  type('Eins ');
  const status = doc.querySelector('#vdd-info-req-status');
  status.value = 'approved';
  status.dispatchEvent(new w.Event('change', { bubbles: true }));
  await sleep(100);
  const meta = sent.find((s) => s.method === 'vdd/planMeta');
  assert.equal(JSON.stringify(meta.params), JSON.stringify({ dir: m.fragments[str].dir, edit: { fields: { 'req:status': 'approved' }, itemType: null, classes: null } }));
  assert.equal(sent.find((s) => s.type === 'execute').plan.focus, null, 'the cursor stays');
  type('Zwei ');
  const undo = () => click(doc.querySelector('[data-tool="undo"]'));
  undo();
  assert.ok(text().includes('Eins') && !text().includes('Zwei'), text().slice(0, 40));
  assert.equal(count('undo'), 0);
  undo();
  assert.equal(count('undo'), 1, 'then the plan');
  assert.ok(text().includes('Eins'));
  await sleep(50);
  undo();
  assert.equal(count('undo'), 1);
  assert.equal(text(), original);

  // Undo from a field of the panel, unless it holds unsaved text.
  const short = doc.querySelector('#vdd-info-shortText');
  short.value = 'Neu';
  key(short, { key: 'z', ctrlKey: true });
  assert.equal(count('undo'), 1);
  // A value that does not match the schema is not written.
  const date = doc.querySelector('#vdd-info-date');
  date.value = 'gestern';
  date.dispatchEvent(new w.Event('change', { bubbles: true }));
  await sleep(50);
  assert.equal(count('rpc', 'vdd/planMeta'), 1);
  assert.equal(date.getAttribute('aria-invalid'), 'true');
  // Escape discards the entry.
  key(date, { key: 'Escape' });
  assert.equal(date.value, '2026-01-01');
  assert.equal(date.getAttribute('aria-invalid'), null);

  // Comments: new one, counter in the title and in the margin.
  const area = doc.querySelector('#vdd-info-comment-new');
  area.value = 'Bitte prüfen';
  area.dispatchEvent(new w.Event('input'));
  key(area, { key: 'Enter', ctrlKey: true });
  await sleep(50);
  assert.equal(sent.find((s) => s.method === 'vdd/planAnnotation').params.text, 'Bitte prüfen');
  const m2 = JSON.parse(JSON.stringify(m));
  m2.fragments[str].annotations = [{ dirName: '@Note', dir: m.fragments[str].dir + '/@Note', itemLevel: false, file: 'text.md', text: 'Bitte prüfen', severity: null, author: 'Kim', date: '2026-12-24' }];
  receive({ type: 'update', model: m2 });
  assert.equal(doc.querySelector('.vdd-info-comment-head span').textContent, 'Kim · 2026-12-24', 'author and date (EDT-011)');
  assert.equal(doc.querySelector('[data-area="comments"] .vdd-area-count').textContent, '1');
  assert.ok(doc.querySelector(`#editor [data-index="${str}"] .vdd-annotation-badge`), 'badge in the margin');
  assert.equal(doc.querySelector('.vdd-info-comment-text').textContent, 'Bitte prüfen');

  // Folded, the title shows a highlighted icon in the colour of the worst comment.
  const badge = () => doc.querySelector('.vdd-area-closed .vdd-area-badge[data-badge="comments"]:not([hidden])');
  assert.equal(badge(), null, 'open: no icon');
  click(doc.querySelector('[data-area="comments"] .vdd-area-toggle'));
  assert.equal(badge().textContent, '1');
  assert.ok(badge().querySelector('svg') && badge().classList.contains('vdd-badge-note'));
  const m3 = JSON.parse(JSON.stringify(m2));
  m3.fragments[str].annotations.push({ ...m2.fragments[str].annotations[0], dirName: '@Err', dir: m.fragments[str].dir + '/@Err', severity: 'err' });
  receive({ type: 'update', model: m3 });
  assert.equal(badge().textContent, '2');
  assert.ok(badge().classList.contains('vdd-badge-error'));
  receive({ type: 'update', model: m });
  assert.equal(badge(), null, 'nothing there: no icon');
  click(doc.querySelector('[data-area="comments"] .vdd-area-toggle'));

  // An object counts as the fragment with the cursor when it is clicked.
  const diagram = m.fragments.findIndex((f: any) => f.kind === 'diagram');
  doc.querySelector(`#editor [data-index="${diagram}"] .vdd-foreign`).dispatchEvent(new w.MouseEvent('mousedown', { bubbles: true }));
  assert.equal(doc.querySelector('.vdd-dock-where b').textContent, m.fragments[diagram].alias);
  assert.ok(doc.querySelector('[data-tool="bold"]').disabled);

  // Outside the layout mode the arrow keys move nothing; in it they do.
  const title = () => doc.querySelector('[data-area="relations"] .vdd-area-toggle');
  key(title(), { key: 'ArrowUp' });
  assert.deepEqual(areas('right'), ['meta', 'relations']);
  const alt = (k: string) => key(doc, { key: k, code: `Key${k.toUpperCase()}`, altKey: true });
  alt('l');
  assert.ok(doc.body.classList.contains('vdd-layout-mode'));
  assert.ok(doc.querySelector('#editor').inert);
  key(title(), { key: 'ArrowUp' });
  assert.deepEqual(areas('right'), ['relations', 'meta']);
  key(title(), { key: 'ArrowLeft' });
  assert.deepEqual(areas('bottom'), ['comments', 'relations']);
  // No command reaches the locked text.
  const plans = count('rpc');
  key(doc, { key: 'ArrowUp', altKey: true });
  assert.equal(count('rpc'), plans);
  key(doc, { key: 'Escape' });
  assert.ok(!doc.body.classList.contains('vdd-layout-mode'));
  assert.ok(!doc.querySelector('#editor').inert);
  const last = () => sent.filter((s) => s.type === 'layout').at(-1).layout;
  assert.equal(last().docks.bottom.join(), 'comments,relations');

  // Discard restores the layout from before the mode, also after a reset.
  alt('l');
  const [reset, discard] = doc.querySelectorAll('.vdd-layout-bar > button');
  click(reset);
  assert.deepEqual(areas('right'), ['meta', 'relations', 'comments']);
  click(discard);
  assert.deepEqual(areas('bottom'), ['comments', 'relations']);

  // Alt+R shows and hides the info areas together.
  alt('r');
  assert.equal(doc.querySelectorAll('.vdd-dock-right, .vdd-dock-bottom').length, 0);
  assert.equal(last().infoOff, true);
  alt('r');
  assert.deepEqual(areas('right'), ['meta']);

  // Narrow window: strips at the sides, the stored layout is unchanged.
  const stored = count('layout');
  w.innerWidth = 500;
  w.dispatchEvent(new w.Event('resize'));
  assert.equal(doc.querySelectorAll('.vdd-dock-strip').length, 2);
  assert.equal(count('layout'), stored);
});

// COL-004: comparison of two Git states.
function compareEditor(display: any = null, width = 1400) {
  const dom = new JSDOM('<!DOCTYPE html><div id="header"></div><div id="editor"></div>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window as any;
  w.innerWidth = width;
  w.document.getSelection = w.document.getSelection ?? (() => null);
  w.Element.prototype.scrollIntoView = () => {};
  w.Range.prototype.getClientRects = () => [];
  w.Range.prototype.getBoundingClientRect = () => ({ left: 0, right: 0, top: 0, bottom: 0 });
  const sent: any[] = [];
  let receive: (msg: any) => void = () => {};
  const fragment = (i: number, name: string, source: string) => ({
    urn: `urn:uuid:${i}`, dir: `/d/${i}`, relPath: i ? `${i}` : '', aliasPath: `D/${i}`, alias: `${i}`, name, kind: i ? 'text' : 'document', depth: i ? 1 : 0,
    content: { kind: 'markdown' }, contentFile: 'text.md', source, links: [], incomingLinks: [], incoming: 0, codeRefs: [], annotations: [], views: [], classes: [], relations: [], placeholders: [], meta: {}, number: null,
  });
  const model = { urn: null, alias: 'D', name: 'Doku', dir: '/d', fragments: [fragment(0, 'Doku', ''), fragment(1, 'Eins', 'Der neue Text bleibt.\n')] };
  const place = (i: number, name: string, dir: string | null) => ({ path: `doc/D/${i}`, aliasPath: `D/${i}`, name, parent: 'Doku', dir });
  const element = (o: any) => ({ urn: null, id: null, changes: [], old: null, new: null, oldBody: null, newBody: null, meta: [], relations: [], comments: [], files: [], predecessors: [], successors: [], ...o });
  const diff: any = {
    from: { spec: 'HEAD', worktree: false, commit: 'a1b2c3d4', short: 'a1b2c3d', date: '2026-12-01T10:00:00+01:00', subject: 'Anfang' },
    to: { spec: '', worktree: true, commit: null, short: null, date: null, subject: null },
    diverged: false,
    counts: { text: 1, deleted: 1, meta: 1 },
    documents: [{ alias: 'D', name: 'Doku', elements: [
      element({ urn: 'urn:uuid:1', name: 'Eins', changes: ['text', 'meta'], old: place(1, 'Eins', null), new: place(1, 'Eins', '/d/1'), oldBody: { file: 'text.md', text: 'Der alte Text bleibt.\n' }, newBody: { file: 'text.md', text: 'Der neue Text bleibt.\n' }, meta: [{ key: 'status', old: 'draft', new: 'approved' }] }),
      element({ urn: 'urn:uuid:2', name: 'Weg', changes: ['deleted'], old: place(2, 'Weg', null), oldBody: { file: 'text.md', text: 'Entfallen\n' } }),
    ] }],
    notCompared: { imported: ['Jira'], generated: [] },
  };
  w.vddHost = {
    post: (msg: any) => {
      sent.push(msg);
      const results: any = { 'vdd/docDiff': diff, 'vdd/gitRefs': { tags: [{ name: 'v26.1.1', date: '2026-11-01T10:00:00+01:00', subject: 'Release' }], branches: [], commits: [] } };
      if (msg.type === 'rpc') setTimeout(() => receive({ type: 'response', id: msg.id, result: results[msg.method] ?? null }), 0);
      if (['execute', 'undo', 'saveHtml'].includes(msg.type)) setTimeout(() => receive({ type: 'response', id: msg.id, result: true }), 0);
    },
    onMessage: (cb: any) => (receive = cb),
  };
  w.eval(fs.readFileSync(bundle, 'utf8'));
  receive({ type: 'load', model, lang: 'de', compare: display });
  const press = (key: string, o: any = {}, target?: any) => (target ?? w.document.querySelector('.vdd-compare') ?? w.document.body).dispatchEvent(new w.KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...o }));
  return { w, doc: w.document, sent, press, diff, receive, model, rpcs: (m: string) => sent.filter((s) => s.method === m) };
}

test('comparison: one text, side by side, filter, states and report (COL-004)', async () => {
  const { w, doc, sent, press, diff, rpcs } = compareEditor();
  press('g', { altKey: true });
  await sleep(20);
  assert.deepEqual(plain(rpcs('vdd/docDiff')[0].params), { dir: '/d', scope: 'dir', range: { from: { rev: 'HEAD' }, to: 'worktree', mergeBase: false } });
  const view = doc.querySelector('.vdd-compare');
  // Words, not lines; the deleted element stays in the list.
  assert.equal(view.querySelector('.vdd-compare-text del').textContent, 'alte');
  assert.equal(view.querySelector('.vdd-compare-text ins').textContent, 'neue');
  assert.deepEqual(Array.from(view.querySelectorAll('.vdd-compare-entry')).map((e: any) => e.textContent), ['±Eins', '−Weg']);
  assert.ok(view.textContent.includes('a1b2c3d · 01.12.2026 · Anfang') && view.textContent.includes('1 importierte Dokumente nicht verglichen'));
  // Next change.
  press('F7');
  assert.ok(view.querySelectorAll('.vdd-compare-entry')[1].classList.contains('vdd-current'));

  // Side by side: each side only its own words; the choice is stored.
  view.querySelector('.vdd-compare-split').click();
  await sleep(5);
  const [left, right] = Array.from(view.querySelectorAll('.vdd-compare-card .vdd-compare-columns')[0].children) as any[];
  assert.equal(left.textContent.trim(), 'Der alte Text bleibt.');
  assert.equal(right.textContent.trim(), 'Der neue Text bleibt.');
  assert.deepEqual(plain(sent.filter((s) => s.type === 'compareView').pop().view), { split: true, source: false });

  // Filter.
  view.querySelector('[data-change=deleted]').click();
  await sleep(5);
  assert.equal(view.querySelectorAll('.vdd-compare-entry').length, 1);

  // Report of what is shown.
  view.querySelector('.vdd-compare-report').click();
  await sleep(20);
  const report = sent.find((s) => s.type === 'saveHtml');
  assert.equal(report.name, 'D-Aenderungen.html');
  assert.ok(report.html.includes('Gelöscht: 1 (ausgeblendet)') && !report.html.includes('Bearbeiten') && !report.html.includes('Entfallen'));

  // Another state by typing; a commit as newer state is read only.
  view.querySelector('.vdd-compare-from').click();
  await sleep(20);
  const input = doc.querySelector('.vdd-compare-search');
  assert.ok(doc.querySelector('.vdd-compare-refs').textContent.includes('v26.1.1'));
  input.value = '01.12.2026';
  diff.to = { ...diff.from };
  press('Enter', {}, input);
  await sleep(20);
  assert.deepEqual(plain(rpcs('vdd/docDiff').pop().params.range.from), { day: '01.12.2026' });
  assert.equal(view.querySelector('.vdd-compare-do-edit'), null);
  assert.ok(view.querySelector('.vdd-compare-worktree'));
  press('Escape');
  await sleep(5);
  assert.equal(doc.querySelector('.vdd-compare'), null);
  w.close();
});

test('comparison: edit, restore and undo (COL-004)', async () => {
  // Side by side is stored, but the window is too narrow for it.
  const { w, doc, sent, press } = compareEditor({ split: true, source: true }, 700);
  press('g', { altKey: true });
  await sleep(20);
  const view = doc.querySelector('.vdd-compare');
  assert.equal(view.querySelector('.vdd-compare-two'), null);
  assert.ok(view.querySelector('.vdd-compare-split').disabled);
  const executed = () => sent.filter((s) => s.type === 'execute');

  // Escape cancels the edit, not the comparison.
  view.querySelector('.vdd-compare-do-edit').click();
  await sleep(5);
  press('Escape', {}, view.querySelector('textarea'));
  assert.equal(view.querySelector('textarea'), null);
  assert.equal(executed().length, 0);

  view.querySelector('.vdd-compare-do-edit').click();
  await sleep(5);
  view.querySelector('textarea').value = 'Dritter Text.';
  press('Enter', { ctrlKey: true }, view.querySelector('textarea'));
  await sleep(30);
  assert.equal(executed().length, 1);
  assert.deepEqual(plain(executed()[0].plan.creates), [{ path: '/d/1/text.md', text: 'Dritter Text.\n', data: null }]);

  view.querySelector('.vdd-compare-restore').click();
  await sleep(30);
  assert.equal(executed()[1].plan.creates[0].text, 'Der alte Text bleibt.\n');
  press('z', { ctrlKey: true });
  await sleep(20);
  assert.equal(sent.filter((s) => s.type === 'undo').length, 1);

  // Formatted: the editor of the document, unchanged text is not written.
  view.querySelector('.vdd-compare-formatted').click();
  await sleep(5);
  view.querySelector('.vdd-compare-do-edit').click();
  await sleep(5);
  assert.equal(view.querySelector('.vdd-compare-edit .ProseMirror').textContent, 'Der neue Text bleibt.');
  view.querySelector('.vdd-compare-save').click();
  await sleep(20);
  assert.equal(executed().length, 2);
  w.close();
});

test('comparison: an element changed meanwhile is not overwritten (COL-004)', async () => {
  const { w, doc, sent, press, receive, model } = compareEditor({ source: true });
  press('g', { altKey: true });
  await sleep(20);
  doc.querySelector('.vdd-compare-do-edit').click();
  await sleep(5);
  const area = doc.querySelector('.vdd-compare textarea');
  area.value = 'Meins';
  const other = { ...model, fragments: model.fragments.map((f: any) => (f.alias === '1' ? { ...f, source: 'Von außen\n' } : f)) };
  receive({ type: 'update', model: other });
  await sleep(20);
  assert.equal(doc.querySelector('.vdd-compare textarea'), area, 'still editing');
  doc.querySelector('.vdd-compare-save').click();
  await sleep(20);
  assert.equal(sent.filter((s) => s.type === 'execute').length, 0);
  assert.equal(doc.querySelector('.vdd-compare textarea').value, 'Meins');
  w.close();
});

test('comparison: formatted text with insertions and without visible content (COL-004)', async () => {
  const { doc, press, diff } = compareEditor();
  const [one, gone] = diff.documents[0].elements;
  // Only inserted words: they have no place in the old text.
  one.oldBody.text = 'Der Text bleibt.\n';
  one.newBody.text = 'Der neue Text bleibt hier.\n';
  gone.oldBody = { file: 'text.txt', text: '<div data-dd-placeholder="glossary"></div>\n' };
  press('g', { altKey: true });
  await sleep(20);
  const [first, second] = Array.from(doc.querySelectorAll('.vdd-compare-card')) as any[];
  assert.deepEqual(Array.from(first.querySelectorAll('.vdd-compare-text ins')).map((e: any) => e.textContent.trim()), ['neue', 'hier']);
  assert.equal(first.querySelector('.vdd-compare-text del'), null);
  // Nothing to see formatted: the source is shown.
  assert.ok(second.querySelector('.vdd-compare-lines').textContent.includes('data-dd-placeholder="glossary"'));
});

test('comparison: a snapshot, compared again only on request (COL-004)', async () => {
  const { w, doc, sent, press, receive, model, rpcs } = compareEditor();
  press('g', { altKey: true });
  await sleep(20);
  const count = () => rpcs('vdd/docDiff').length;
  const card = doc.querySelector('.vdd-compare-card');
  assert.match(doc.querySelector('.vdd-compare-made').textContent, /verglichen um \d/);
  // The window gets the focus, files and Git state change elsewhere.
  receive({ type: 'gitStatus', status: { fragments: { '/d/1': 'modified' }, deleted: [] } });
  receive({ type: 'update', model: { ...model, fragments: model.fragments.map((f: any) => (f.alias === '1' ? { ...f, source: 'Von außen\n' } : f)) } });
  await sleep(50);
  assert.equal(count(), 1);
  assert.equal(doc.querySelector('.vdd-compare-card'), card, 'not drawn again');
  // Changing an outdated element would lose the other change: compared again instead.
  doc.querySelector('.vdd-compare-restore').click();
  await sleep(50);
  assert.equal(sent.filter((s) => s.type === 'execute').length, 0);
  assert.equal(count(), 2);
  doc.querySelector('.vdd-compare-reload').click();
  await sleep(50);
  assert.equal(count(), 3);
  // Several requests while one runs: one more, not one each.
  for (let i = 0; i < 10; i++) doc.querySelector('.vdd-compare-reload').click();
  await sleep(50);
  assert.equal(count(), 5);
  w.close();
});

test('comparison: lists as DocDir reads them, not as source (PRV-001)', async () => {
  const { doc, press, diff } = compareEditor();
  const [one] = diff.documents[0].elements;
  one.oldBody.text = '# Titel\n- **Art**: alt\n    - tief\n';
  one.newBody.text = '# Titel\n- **Art**: neu\n    - tief\n';
  press('g', { altKey: true });
  await sleep(20);
  const text = doc.querySelector('.vdd-compare-text');
  assert.equal(text.querySelector('pre'), null);
  assert.equal(text.querySelector('ul > li > ul > li').textContent, 'tief');
  assert.equal(text.querySelector('li strong').textContent, 'Art');
  assert.equal(text.querySelector('del').textContent, 'alt');
  assert.equal(text.querySelector('ins').textContent, 'neu');
});

// CHK-006: overview of the problems, hint and repair at the element.
test('check: problems of the document and of all documents', async () => {
  const { w, doc, sent, receive, model } = compareEditor();
  const problem = (o: any) => ({ severity: 'warning', code: 'list-joined', message: 'Aufzählung direkt unter Text', urn: 'urn:uuid:1', name: 'Eins', aliasPath: 'D/1', document: 'Doku', dir: '/d/1', file: 'text.md', line: 3, ...o });
  const post = w.vddHost.post;
  w.vddHost.post = (msg: any) => {
    if (msg.method !== 'vdd/problems') return post(msg);
    sent.push(msg);
    const own = [problem({ severity: 'error', code: 'html-unknown', message: '<name> gilt als HTML' }), problem({})];
    setTimeout(() => receive({ type: 'response', id: msg.id, result: msg.params.scope === 'all' ? [...own, problem({ dir: '/x/2', urn: 'urn:uuid:9', name: 'Fern', document: 'Andere' })] : own }), 0);
  };
  const click = (e: any) => e.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const open = async () => {
    doc.body.dispatchEvent(new w.KeyboardEvent('keydown', { key: 'd', altKey: true, bubbles: true, cancelable: true }));
    const item = Array.from(doc.querySelectorAll('button, [role="menuitem"]') as any[]).find((e) => e.textContent.startsWith('Dokument prüfen…'));
    click(item);
    await sleep(20);
  };
  await open();
  const entries = () => Array.from(doc.querySelectorAll('.vdd-check-entry')) as any[];
  assert.deepEqual(entries().map((e) => e.className.match(/vdd-check-(error|warning)/)[1]), ['error', 'warning']);
  assert.ok(entries()[1].textContent.includes('text.md:3'));
  assert.equal(doc.querySelectorAll('.vdd-check-element').length, 1, 'one element');
  const box = doc.querySelector('[data-severity="error"]');
  box.checked = false;
  box.dispatchEvent(new w.Event('change'));
  assert.equal(entries().length, 1);
  const all = doc.querySelector('.vdd-check-all');
  all.checked = true;
  all.dispatchEvent(new w.Event('change'));
  await sleep(20);
  assert.deepEqual(Array.from(doc.querySelectorAll('.vdd-check h3')).map((e: any) => e.textContent), ['Doku', 'Andere']);
  click(entries()[1]);
  assert.equal(doc.querySelector('.vdd-check'), null);
  assert.equal(sent.find((s) => s.type === 'openFragment').dir, '/x/2');

  // The hint at the element: only tables are called so.
  const m = JSON.parse(JSON.stringify(model));
  m.fragments[1].textProblems = [{ code: 'list-joined', severity: 'warning', message: 'Aufzählung' }, { code: 'table-pipe', severity: 'warning', message: 'Zeile' }];
  m.fragments[1].textRepair = true;
  receive({ type: 'update', model: m });
  const banner = doc.querySelector('.vdd-text-banner');
  assert.deepEqual(Array.from(banner.querySelectorAll('div')).map((e: any) => e.textContent), ['Aufzählung', 'Tabelle: Zeile']);
  click(banner.querySelector('button'));
  await sleep(20);
  assert.equal(sent.filter((s) => s.method === 'vdd/planRepairText').length, 1);

  // Suggestions: one box per rule, each can be switched off (CHK-007).
  const n = JSON.parse(JSON.stringify(model));
  n.fragments[1].suggestions = [{ code: 'id-unlinked', message: 'A-1', fix: true }, { code: 'id-unlinked', message: 'A-2', fix: true }, { code: 'caption-missing', message: 'Tabelle', fix: false }];
  receive({ type: 'update', model: n });
  const boxes = Array.from(doc.querySelectorAll('.vdd-suggestion')) as any[];
  assert.deepEqual(boxes.map((b) => Array.from(b.querySelectorAll('button')).map((x: any) => x.textContent)), [['Verlinken', 'Hier ausblenden', 'Regel abschalten'], ['Hier ausblenden', 'Regel abschalten']]);
  click(boxes[0].querySelector('button'));
  await sleep(20);
  const { dir, code, action } = sent.find((s) => s.method === 'vdd/planSuggestion').params;
  assert.deepEqual([dir, code, action], [n.fragments[1].dir, 'id-unlinked', 'link']);
});

// CHK-007: the suggestions lead to splitting and converting.
test('suggestions: split a long text and convert an object in the text', async () => {
  const { w, doc, sent, receive, model } = compareEditor();
  const click = (e: any) => e.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const m = JSON.parse(JSON.stringify(model));
  const f = m.fragments[1];
  f.source = 'Eins a b c d e\n\nZwei a b c d e\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nDrei a b c d e\n';
  f.suggestions = [{ code: 'object-inline', message: 'Tabelle', fix: true }, { code: 'text-long', message: 'Lang', fix: true }];
  receive({ type: 'update', model: m });
  await sleep(20);
  const button = (text: string) => (Array.from(doc.querySelectorAll('.vdd-suggestion button')) as any[]).find((b) => b.textContent === text);
  click(button('Teilen…'));
  const from = doc.querySelector('.vdd-split-from');
  assert.equal(from.options.length, 3);
  assert.equal(from.value, '2', 'the middle is suggested');
  from.value = '1';
  click((Array.from(doc.querySelectorAll('.vdd-dialog button')) as any[]).find((b) => b.textContent === 'Teilen'));
  await sleep(20);
  const split = sent.find((s) => s.method === 'vdd/planSplit').params;
  assert.equal(split.first, 'Eins a b c d e');
  assert.ok(split.second.startsWith('Zwei') && split.second.endsWith('Drei a b c d e'));

  const post = w.vddHost.post;
  w.vddHost.post = (msg: any) => {
    if (msg.method !== 'vdd/promoteInfo') return post(msg);
    sent.push(msg);
    setTimeout(() => receive({ type: 'response', id: msg.id, error: 'Test' }), 0);
  };
  click(button('In eigenes Fragment…'));
  await sleep(20);
  const p = sent.find((s) => s.method === 'vdd/promoteInfo').params;
  assert.ok(p.before.endsWith('Zwei a b c d e') && p.object.startsWith('| a | b |') && p.after === 'Drei a b c d e');
});
