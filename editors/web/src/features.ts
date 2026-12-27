// Further functions of the visual editor (Phase 2): diagrams, tables,
// placeholders and comments (EDT-006 … EDT-011), views (EDT-014), meta data
// form and requirement lists (EDT-009, SCH-004), split/merge (STR-007),
// copy and move across documents (EDT-012, DEL-003), history and changes
// (LIN-005, COL-002, COL-004), preview (PRV-001) and templates (SCH-006).

import { openCheck } from './checkview';
import { openCompare } from './compare';
import { confirm, h, MenuItem, modal, prompt, toast } from './dialog';
import { exportHtml, renderPreview, previewPage } from './preview';
import { diagramTypes } from './objects';
import { isObject, promoteObject } from './promote';
import { commentInfo } from './nav';
import * as rpc from './rpc';
import { FragmentRef, fragmentSearch } from './search';
import * as keys from './keys';
import { keyLabel } from './toolbar';
import * as trace from './trace';
import * as st from './structure';
import { Context, DeleteImpact, deleteDialog, insert, Placement, Plan, run } from './structure';
import { editHtmlTable, editTable, findHtmlTable, parseCsv, parseMarkdownTable, serializeCsv, csvLine, Table } from './tables';
import type { DocAnnotation, DocFragment, DocumentModel, GitStatus } from './types';

export interface Ctx extends Context {
  jump(index: number): void;
  openFragment(dir: string): void;
  /** Re-applies view filter and Git markers to the rendered document. */
  refreshMarkers(): void;
  /** Shows the DocDir HTML export at a fragment (EDT-015). */
  showDocDir(urn: string | null): void;
  /** Opens an element of another document (`urn:…`) or a web address. */
  openLink(target: string): void;
  /** Picture of a diagram drawn by the last DocDir build (EDT-008). */
  rendered(f: DocFragment): { src: string; outdated: boolean } | null;
}

// ------------------------------------------------------------------ state

let currentView: string | null = null;
let git: GitStatus = { fragments: {}, deleted: [] };

export function setGitStatus(s: GitStatus): void {
  git = s;
}

export function gitOf(dir: string): 'new' | 'modified' | undefined {
  return git.fragments[dir];
}

export function deletedFragments(): string[] {
  return git.deleted;
}

export function view(): string | null {
  return currentView;
}

export function setView(v: string | null): void {
  currentView = v;
}

/** Views used in the document (EDT-014). */
export function allViews(m: DocumentModel): string[] {
  return [...new Set(m.fragments.flatMap((f) => f.views))].sort();
}

/** Whether fragment `index` or an ancestor is excluded from the current view. */
export function hiddenByView(m: DocumentModel, index: number): boolean {
  if (!currentView) return false;
  const f = m.fragments[index];
  return m.fragments.some(
    (a) => (a === f || f.relPath.startsWith(a.relPath === '' ? '' : a.relPath + '/')) && a.views.length > 0 && !a.views.includes(currentView!),
  );
}

// ---------------------------------------------------------------- helpers

function sep(dir: string): string {
  return dir.includes('\\') ? '\\' : '/';
}

export function join(dir: string, name: string): string {
  return `${dir}${sep(dir)}${name}`;
}

/** Writes files through a plan, so that the change can be undone. */
async function writeFiles(ctx: Context, files: [string, string][], focus: string): Promise<void> {
  await run(ctx, Promise.resolve(filesPlan(files, [], focus)));
}

/** Plan that writes files with this content and deletes paths. */
export function filesPlan(files: [string, string][], deletes: string[] = [], focus: string | null = null): Plan {
  return { edits: [], renames: [], creates: files.map(([path, text]) => ({ path, text, data: null })), deletes, lineage: [], lineageFile: null, focus } as unknown as Plan;
}

function placementFor(f: DocFragment): Placement {
  return f.depth === 0 ? 'first-child' : 'after';
}

/** Multi-line text input; null if cancelled. */
export function promptText(t: Ctx['t'], title: string, value = ''): Promise<string | null> {
  return new Promise((resolve) => {
    modal((close) => {
      const area = h('textarea', { rows: '8', class: 'vdd-textarea' });
      area.value = value;
      const done = (v: string | null) => {
        close();
        resolve(v);
      };
      const ok = h('button', { class: 'vdd-primary' }, t('Save', 'Speichern'));
      ok.addEventListener('click', () => done(area.value));
      const cancel = h('button', {}, t('Cancel', 'Abbrechen'));
      cancel.addEventListener('click', () => done(null));
      area.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) done(area.value);
      });
      setTimeout(() => area.focus(), 0);
      return h('div', {}, h('h2', {}, title), area, h('p', { class: 'vdd-hint' }, t('Ctrl+Enter saves.', 'Strg+Enter speichert.')), h('div', { class: 'vdd-buttons' }, cancel, ok));
    });
  });
}

// ------------------------------------------------------------- insertion

const PLACEHOLDERS: [string, string, string, string][] = [
  [
    'abbreviations',
    'List of abbreviations',
    'Abkürzungsverzeichnis',
    '<table>\n  <thead>\n    <tr><th>Abkürzung</th><th>Bedeutung</th></tr>\n  </thead>\n  <tbody data-dd-placeholder="abbreviation-rows"/>\n</table>',
  ],
  ['glossary', 'Glossary', 'Glossar', '<div data-dd-placeholder="glossary" />'],
  ['definitions', 'Definitions', 'Definitionen', '<div data-dd-placeholder="definitions" />'],
  ['applicable', 'Applicable documents', 'Anzuwendende Dokumente', '<div data-dd-placeholder="applicable-docs" />'],
  ['referenced', 'Referenced documents', 'Referenzierte Dokumente', '<div data-dd-placeholder="referenced-docs" />'],
];

async function insertDiagram(ctx: Ctx, f: DocFragment, ext: string, source: string): Promise<void> {
  const { t } = ctx;
  const caption = await prompt(
    t('Insert diagram', 'Diagramm einfügen'),
    t('Caption (empty: diagram without figure)', 'Beschriftung (leer: Diagramm ohne Abbildung)'),
    '',
    t('Insert', 'Einfügen'),
    t('Cancel', 'Abbrechen'),
  );
  if (caption !== null) await insert(ctx, f, placementFor(f), { kind: 'diagram', ext, source, caption: caption.trim() });
}

async function insertTable(ctx: Ctx, f: DocFragment): Promise<void> {
  const { t } = ctx;
  const cols = [1, 2, 3].map((i) => t(`Column ${i}`, `Spalte ${i}`));
  const table = await editTable(
    { header: cols, rows: [['', '', ''], ['', '', '']], caption: null },
    { t, title: t('New table', 'Neue Tabelle'), shape: true, caption: true },
  );
  if (table) await insert(ctx, f, placementFor(f), { kind: 'table', csv: serializeCsv(table) });
}

/** Trace table: relations between two parts of the documents (EDT-010). */
async function insertTraceTable(ctx: Ctx, f: DocFragment): Promise<void> {
  const { t } = ctx;
  const source = await pickPlace(ctx, t('Trace table: source part', 'Trace-Tabelle: Quellteil'), false);
  if (!source) return;
  const target = await pickPlace(ctx, t('Trace table: target part', 'Trace-Tabelle: Zielteil'), false);
  if (!target) return;
  const rel = await prompt(t('Trace table', 'Trace-Tabelle'), t('Relation type', 'Relationstyp'), 'refine', t('Insert', 'Einfügen'), t('Cancel', 'Abbrechen'));
  if (!rel?.trim()) return;
  const markdown =
    `<table>\n  <caption>${t('Traceability', 'Verfolgbarkeit')} (${rel.trim()})</caption>\n  <thead>\n    <tr><th>${source.target.name}</th><th>${target.target.name}</th></tr>\n  </thead>\n` +
    `  <tbody data-dd-placeholder="relation-rows" data-dd-relation-source="source" data-dd-relation-destination="target" data-dd-relation-type="${rel.trim()}" data-dd-relation-direction="direct" />\n</table>`;
  await insert(ctx, f, placementFor(f), {
    kind: 'text',
    markdown,
    relations: [`dd:${source.target.urn}?rel=source`, `dd:${target.target.urn}?rel=target`],
  });
}

export async function addComment(ctx: Ctx, f: DocFragment): Promise<void> {
  const { t } = ctx;
  const text = await promptText(t, t('New comment', 'Neuer Kommentar'));
  if (text?.trim()) await run(ctx, rpc.call<Plan>('vdd/planAnnotation', { dir: f.dir, text, itemLevel: false }));
}

/** One entry per diagram format; those the DocDir of the document does not draw are disabled (CHK-005). */
function diagramItems(ctx: Ctx, f: DocFragment): MenuItem[] {
  const { t } = ctx;
  return diagramTypes().map(({ ext, name, template, since }) => {
    const reason = ctx.model().docdirLacks?.[ext];
    const from = since ? t(`from DocDir ${since}`, `ab DocDir ${since}`) : t('not in this DocDir', 'nicht in diesem DocDir');
    return { label: name, hint: reason ? from : `object.${ext}`, tip: reason, disabled: !!reason, run: () => void insertDiagram(ctx, f, ext, template) };
  });
}

/** Diagrams, tables, placeholders and comments (EDT-008, EDT-006, EDT-010, EDT-011). */
export function insertItems(ctx: Ctx, index: number): (MenuItem | null)[] {
  const { t } = ctx;
  const f = ctx.model().fragments[index];
  return [
    ...diagramItems(ctx, f).map((it) => ({ ...it, label: `${t('Diagram', 'Diagramm')}: ${it.label}` })),
    { label: t('Table…', 'Tabelle…'), run: () => void insertTable(ctx, f) },
    null,
    ...PLACEHOLDERS.map(([, en, de, markdown]) => ({
      label: `${t('Placeholder', 'Platzhalter')}: ${t(en, de)}`,
      run: () => void insert(ctx, f, placementFor(f), { kind: 'text', markdown }),
    })),
    { label: `${t('Placeholder', 'Platzhalter')}: ${t('Trace table…', 'Trace-Tabelle…')}`, run: () => void insertTraceTable(ctx, f) },
    null,
    { label: t('Comment…', 'Kommentar…'), run: () => void addComment(ctx, f) },
  ];
}

// ------------------------------------------------------------ annotations

/** Comments and build annotations of a fragment (EDT-011). */
export function showAnnotations(ctx: Ctx, f: DocFragment): void {
  const { t } = ctx;
  modal((close) => {
    const list = h('div', { class: 'vdd-annotations' });
    for (const a of f.annotations) {
      const edit = h('button', {}, t('Edit', 'Bearbeiten'));
      edit.addEventListener('click', async () => {
        close();
        const text = await promptText(t, commentInfo(t, a), a.text);
        if (text !== null) await writeFiles(ctx, [[join(a.dir, a.file ?? 'text.md'), text.endsWith('\n') ? text : text + '\n']], f.dir);
      });
      const del = h('button', { class: 'vdd-danger' }, t('Delete', 'Löschen'));
      del.addEventListener('click', async () => {
        if (!(await confirm(t('Delete comment', 'Kommentar löschen'), commentInfo(t, a), t('Delete', 'Löschen'), t('Cancel', 'Abbrechen')))) return;
        close();
        await run(ctx, Promise.resolve(filesPlan([], [a.dir], f.dir)));
      });
      list.append(
        h(
          'div',
          { class: `vdd-annotation${a.severity ? ` vdd-sev-${a.severity}` : ''}` },
          h('div', { class: 'vdd-annotation-head', title: a.dirName }, commentInfo(t, a), a.severity ? h('span', { class: 'vdd-hint' }, ` · ${a.severity}`) : null),
          h('div', { class: 'vdd-annotation-text' }, a.text.trim() || t('(no text)', '(ohne Text)')),
          h('div', { class: 'vdd-buttons' }, edit, del),
        ),
      );
    }
    const add = h('button', { class: 'vdd-primary' }, t('Add comment…', 'Kommentar hinzufügen…'));
    add.addEventListener('click', () => {
      close();
      void addComment(ctx, f);
    });
    const cancel = h('button', {}, t('Close', 'Schließen'));
    cancel.addEventListener('click', close);
    return h('div', {}, h('h2', {}, `${t('Comments', 'Kommentare')}: ${f.name}`), list, h('div', { class: 'vdd-buttons' }, cancel, add));
  });
}

/** The most severe annotation level, for the margin marker. */
export function annotationLevel(a: DocAnnotation[]): string {
  const order = ['crit', 'err', 'warning'];
  return order.find((s) => a.some((x) => x.severity === s)) ?? 'note';
}

// -------------------------------------------------------- meta data form

function valueText(v: unknown): string {
  if (v === null || v === undefined) return '';
  if (Array.isArray(v)) return v.map(String).join(', ');
  if (typeof v === 'object') return JSON.stringify(v);
  return String(v);
}

// Meta data dialog (EDT-009): metaform.ts.
export { metaForm } from './metaform';
import { metaForm } from './metaform';
import { saveAsType } from './newfragment';

// ------------------------------------------------------ list view (SCH-004)

/** Fragments with meta data of one schema as a sortable table. */
export function listView(ctx: Ctx): void {
  const { t } = ctx;
  const m = ctx.model();
  const prefixes = [...new Set(m.fragments.flatMap((f) => Object.keys(f.meta).filter((k) => k.includes(':') && !k.startsWith('@')).map((k) => k.split(':')[0])))].sort();
  if (!prefixes.length) {
    toast(t('No fragment of this document uses a meta schema.', 'Kein Element dieses Dokuments nutzt ein Metadaten-Schema.'));
    return;
  }
  modal((close) => {
    const sel = h('select', {}, ...prefixes.map((p) => h('option', { value: p }, p)));
    if (prefixes.includes('req')) sel.value = 'req';
    const filter = h('input', { type: 'search', placeholder: t('Filter…', 'Filtern…') });
    const table = h('table', { class: 'vdd-list-table' });
    let sortKey = '';
    let sortDir = 1;
    const draw = () => {
      const p = sel.value;
      const rows = m.fragments.map((f, i) => ({ f, i })).filter(({ f }) => Object.keys(f.meta).some((k) => k.startsWith(p + ':')));
      const keys = [...new Set(rows.flatMap(({ f }) => Object.keys(f.meta).filter((k) => k.startsWith(p + ':'))))].sort();
      const q = filter.value.trim().toLowerCase();
      const cell = (f: DocFragment, k: string) => (k === '#id' ? f.alias : k === '#name' ? f.name : valueText(f.meta[k]));
      const shown = rows
        .filter(({ f }) => !q || [f.alias, f.name, ...keys.map((k) => cell(f, k))].join(' ').toLowerCase().includes(q))
        .sort((a, b) => (sortKey ? cell(a.f, sortKey).localeCompare(cell(b.f, sortKey), undefined, { numeric: true }) * sortDir : 0));
      table.textContent = '';
      const head = h('tr');
      for (const [k, label] of [['#id', 'ID'], ['#name', t('Name', 'Name')], ...keys.map((k) => [k, k.split(':')[1]])]) {
        const th = h('th', { title: k }, label + (sortKey === k ? (sortDir > 0 ? ' ▲' : ' ▼') : ''));
        th.addEventListener('click', () => {
          sortDir = sortKey === k ? -sortDir : 1;
          sortKey = k;
          draw();
        });
        head.append(th);
      }
      table.append(h('thead', {}, head));
      const body = h('tbody');
      for (const { f, i } of shown) {
        const tr = h('tr', { class: 'vdd-list-row' }, h('td', {}, f.alias), h('td', {}, f.name), ...keys.map((k) => h('td', {}, valueText(f.meta[k]))));
        tr.addEventListener('click', () => {
          close();
          ctx.jump(i);
        });
        body.append(tr);
      }
      table.append(body);
    };
    sel.addEventListener('change', draw);
    filter.addEventListener('input', draw);
    draw();
    const cancel = h('button', {}, t('Close', 'Schließen'));
    cancel.addEventListener('click', close);
    return h(
      'div',
      { class: 'vdd-list-view' },
      h('h2', {}, t('List view', 'Listenansicht')),
      h('div', { class: 'vdd-row' }, h('label', {}, t('Schema ', 'Schema '), sel), filter),
      h('div', { class: 'vdd-grid-wrap' }, table),
      h('div', { class: 'vdd-buttons' }, cancel),
    );
  });
}

// ------------------------------------------------- split, merge, convert

export async function splitHere(ctx: Ctx, index: number): Promise<void> {
  const { t } = ctx;
  const f = ctx.model().fragments[index];
  const parts = ctx.splitParts(index);
  if (!parts) {
    toast(t('Place the cursor in the paragraph where the new part begins.', 'Den Cursor in den Absatz setzen, mit dem der neue Teil beginnt.'), true);
    return;
  }
  splitDialog(ctx, f, () => parts, h('p', {}, t('The text from the cursor on becomes a new fragment; the first part keeps the URN and all links.', 'Der Text ab dem Cursor wird ein neues Element; der erste Teil behält URN und alle Links.')));
}

/** Splits a long text where the user chooses; suggested: near the middle (CHK-007). */
export function splitLong(ctx: Ctx, index: number): void {
  const { t } = ctx;
  const f = ctx.model().fragments[index];
  const texts = ctx.blockTexts(index);
  const at = splitPoint(texts);
  if (!at) {
    toast(t('The text has only one paragraph or is shown as source.', 'Der Text hat nur einen Absatz oder wird als Quelltext angezeigt.'), true);
    return;
  }
  const label = (s: string) => {
    const line = s.replace(/^#+\s+/, '').replace(/\s+/g, ' ');
    return line.length > 70 ? line.slice(0, 69) + '…' : line;
  };
  const from = h('select', { class: 'vdd-split-from' }, ...texts.slice(1).map((s, i) => h('option', { value: String(i + 1) }, label(s))));
  from.value = String(at);
  splitDialog(
    ctx,
    f,
    () => ctx.splitParts(index, Number(from.value)),
    h('p', {}, t('The first part keeps the URN and all links.', 'Der erste Teil behält URN und alle Links.')),
    h('p', {}, h('label', {}, t('The new fragment begins with ', 'Das neue Element beginnt mit '), from)),
  );
}

/** Block nearest to the middle of a text, preferably a heading; 0 if there is none. */
export function splitPoint(texts: string[]): number {
  const words = texts.map((s) => s.split(/\s+/).length);
  const total = words.reduce((a, b) => a + b, 0);
  let before = 0;
  let best = 0;
  let distance = Infinity;
  texts.forEach((s, i) => {
    const heading = /^#+\s/.test(s);
    // A part should not end with a heading.
    if (i > 0 && !(/^#+\s/.test(texts[i - 1]) && !heading)) {
      const d = Math.abs(before - total / 2) - (heading ? total / 4 : 0);
      if (d < distance) [best, distance] = [i, d];
    }
    before += words[i];
  });
  return best;
}

/** Converts the first table, image or diagram of a text (CHK-007, STR-018). */
export async function promoteFirst(ctx: Ctx, index: number): Promise<void> {
  const { t } = ctx;
  const block = ctx.blockTexts(index).findIndex(isObject);
  const parts = ctx.objectParts(index, block < 0 ? undefined : block);
  if (parts) await promoteObject(ctx, index, parts);
  else toast(t('Please switch off the source view of the element first.', 'Bitte zuerst die Quelltextansicht des Elements ausschalten.'), true);
}

function splitDialog(ctx: Ctx, f: DocFragment, choice: () => [string, string] | null, ...content: HTMLElement[]): void {
  const { t } = ctx;
  modal((close) => {
    const relate = h('input', { type: 'checkbox' });
    const ok = h('button', { class: 'vdd-primary' }, t('Split', 'Teilen'));
    ok.addEventListener('click', () => {
      const parts = choice();
      close();
      if (parts) void run(ctx, rpc.call<Plan>('vdd/planSplit', { dir: f.dir, first: parts[0], second: parts[1], relate: relate.checked }));
    });
    const cancel = h('button', {}, t('Cancel', 'Abbrechen'));
    cancel.addEventListener('click', close);
    return h(
      'div',
      {},
      h('h2', {}, t('Split text', 'Text teilen')),
      ...content,
      h('label', {}, relate, t(' Add relation "split-from" to the new part', ' Relation „split-from“ am neuen Teil anlegen')),
      h('div', { class: 'vdd-buttons' }, cancel, ok),
    );
  });
}

export async function mergeNext(ctx: Ctx, index: number): Promise<void> {
  const { t } = ctx;
  ctx.flush();
  const m = ctx.model();
  const f = m.fragments[index];
  let impact: DeleteImpact;
  try {
    impact = await rpc.call<DeleteImpact>('vdd/mergeImpact', { dir: f.dir });
  } catch (e) {
    toast((e as Error).message, true);
    return;
  }
  const next = m.fragments.find((x) => x.dir === impact.target.dir);
  const what = `„${impact.target.name}“`;
  if (!impact.links.length || !next) {
    if (await confirm(t('Merge', 'Zusammenführen'), t(`Merge ${what} into this text?`, `${what} in diesen Text übernehmen?`), t('Merge', 'Zusammenführen'), t('Cancel', 'Abbrechen'))) {
      await run(ctx, rpc.call<Plan>('vdd/planMerge', { dir: f.dir }));
    }
    return;
  }
  // Links to the merged fragment: preset "update" to this fragment (LIN-002).
  deleteDialog(ctx, next, impact, what, {
    title: t('Merge', 'Zusammenführen'),
    okLabel: t('Merge', 'Zusammenführen'),
    preset: { urn: f.urn, name: f.name, aliasPath: f.aliasPath, kind: f.kind, dir: f.dir },
    plan: (resolutions) => rpc.call<Plan>('vdd/planMerge', { dir: f.dir, resolutions }),
  });
}

function isSplitParent(m: DocumentModel, f: DocFragment, kind: string): boolean {
  return !!f.source?.includes('data-dd-placeholder="subfragments"') && m.fragments.some((c) => c.relPath.startsWith(f.relPath + '/') && c.depth === f.depth + 1 && (c.kind === kind || c.itemType === 'li'));
}

function children(m: DocumentModel, f: DocFragment): DocFragment[] {
  return m.fragments.filter((c) => c.relPath.startsWith(f.relPath + '/') && c.depth === f.depth + 1);
}

/** Grid editor for CSV tables and split tables (EDT-006). */
export async function editTableOf(ctx: Ctx, f: DocFragment): Promise<void> {
  const { t } = ctx;
  const m = ctx.model();
  const convert = (method: string) => ({ label: method.includes('Split') ? t('Split into rows', 'In Zeilen-Elemente teilen') : t('Join rows', 'Zeilen zusammenführen'), run: () => void run(ctx, rpc.call<Plan>(method, { dir: f.dir })) });
  if (f.content.kind === 'csv') {
    const table = await editTable(parseCsv(f.source ?? ''), { t, title: f.name, shape: true, caption: true, extra: [convert('vdd/planSplitTable')] });
    if (table) await writeFiles(ctx, [[join(f.dir, 'text.csv'), serializeCsv(table)]], f.dir);
    return;
  }
  if (isSplitParent(m, f, 'table-row')) {
    const rows = children(m, f);
    const header = [...(f.source ?? '').matchAll(/<th(?:\s[^>]*)?>([\s\S]*?)<\/th>/g)].map((x) => x[1].trim());
    const table: Table = { header, rows: rows.map((r) => parseCsv(`x\n${r.source ?? ''}`).rows[0] ?? []), caption: null };
    const edited = await editTable(table, { t, title: f.name, shape: false, caption: false, header: false, extra: [convert('vdd/planJoinTable')] });
    if (!edited) return;
    const files: [string, string][] = [];
    rows.forEach((r, i) => {
      const line = csvLine(edited.rows[i]) + '\n';
      if (line !== r.source) files.push([join(r.dir, 'text.row.csv'), line]);
    });
    if (files.length) await writeFiles(ctx, files, f.dir);
  }
}

/** Repairs the known problems in the content of a fragment (CHK-004, CHK-006). */
export async function repairText(ctx: Ctx, f: DocFragment): Promise<void> {
  ctx.flush();
  await run(ctx, rpc.call<Plan>('vdd/planRepairText', { dir: f.dir }));
}

/** Links the plain IDs of a fragment, or switches a hint off (CHK-007). */
export async function suggestion(ctx: Ctx, f: DocFragment, code: string, action: 'link' | 'ignore' | 'off'): Promise<void> {
  ctx.flush();
  await run(ctx, rpc.call<Plan>('vdd/planSuggestion', { dir: f.dir, code, action }));
}

/** HTML table of an HTML fragment (`text.txt`), with merged cells (EDT-006). */
export async function editHtmlTableOf(ctx: Ctx, f: DocFragment): Promise<void> {
  const src = f.source ?? '';
  const edited = await editHtmlTable(src, { t: ctx.t, title: f.name });
  if (edited !== null && edited !== src) await writeFiles(ctx, [[join(f.dir, f.contentFile ?? 'text.txt'), edited]], f.dir);
}

/** Conversions offered for a fragment (EDT-006, EDT-007, STR-007). */
function convertItems(ctx: Ctx, index: number): MenuItem[] {
  const { t } = ctx;
  const m = ctx.model();
  const f = m.fragments[index];
  const out: MenuItem[] = [];
  const call = (method: string) => () => void run(ctx, rpc.call<Plan>(method, { dir: f.dir }));
  const md = f.content.kind === 'markdown' && !f.generated;
  if (md) {
    out.push({ label: t('Split here', 'Hier teilen'), run: () => void splitHere(ctx, index) });
    const next = m.fragments.slice(index + 1).find((x) => x.depth <= f.depth);
    if (next && next.depth === f.depth && next.content.kind === 'markdown' && !children(m, next).length) {
      out.push({ label: t('Merge with next', 'Mit nächstem zusammenführen'), run: () => void mergeNext(ctx, index) });
    }
    // The menu takes the focus: remember the object at the cursor now.
    const parts = ctx.objectParts(index);
    if (parts) {
      out.push({
        label: t('Into its own fragment…', 'In eigenes Fragment…'),
        tip: t('table, image or diagram at the cursor, with caption and name', 'Tabelle, Bild oder Diagramm am Cursor, mit Beschriftung und Name'),
        hint: key(ctx, 'fragment.promote'),
        run: () => void promoteObject(ctx, index, parts),
      });
    }
  }
  const body = (f.source ?? '').split('\n').filter((l) => !/^\[[^\]]+\]:\s/.test(l)).join('\n').trimEnd();
  if (f.content.kind === 'csv' || isSplitParent(m, f, 'table-row')) out.push({ label: t('Edit table…', 'Tabelle bearbeiten…'), run: () => void editTableOf(ctx, f) });
  else if (f.content.kind === 'html' && !f.yamlSource && findHtmlTable(f.source ?? '')) {
    out.push({ label: t('Edit table…', 'Tabelle bearbeiten…'), run: () => void editHtmlTableOf(ctx, f) });
  }
  if ((f.content.kind === 'csv' || (md && parseMarkdownTable(body))) && !children(m, f).length) {
    out.push({ label: t('Split table into rows', 'Tabelle in Zeilen-Elemente teilen'), run: call('vdd/planSplitTable') });
  }
  if (f.content.kind === 'html' && isSplitParent(m, f, 'table-row')) out.push({ label: t('Join split table', 'Geteilte Tabelle zusammenführen'), run: call('vdd/planJoinTable') });
  if (md && /(^|\n)[-*+] [^\n]*(\n( {2,}[^\n]*|))*$/.test(body) && !children(m, f).length) {
    out.push({ label: t('Split list into items', 'Liste in Elemente teilen'), run: call('vdd/planSplitList') });
  }
  if (md && isSplitParent(m, f, 'list-item')) out.push({ label: t('Join split list', 'Geteilte Liste zusammenführen'), run: call('vdd/planJoinList') });
  return out;
}

// --------------------------------------------- copy and move (EDT-012, DEL-003)

const PLACEMENTS: [Placement, string, string][] = [
  ['after', 'after', 'danach'],
  ['before', 'before', 'davor'],
  ['last-child', 'as last subfragment', 'als letztes Unterelement'],
  ['first-child', 'as first subfragment', 'als erstes Unterelement'],
];

/** Target fragment (any document) and placement. */
export function pickPlace(ctx: Context, title: string, withPlacement = true): Promise<{ target: FragmentRef; placement: Placement } | null> {
  const { t } = ctx;
  return new Promise((resolve) => {
    modal((close) => {
      const sel = h('select', {}, ...PLACEMENTS.map(([p, en, de]) => h('option', { value: p }, t(en, de))));
      const finish = (r: FragmentRef | null) => {
        close();
        resolve(r ? { target: r, placement: sel.value as Placement } : null);
      };
      const search = fragmentSearch({ t, placeholder: t('Search target in all documents…', 'Ziel in allen Dokumenten suchen…'), onPick: (r) => finish(r), onEscape: () => finish(null) });
      const cancel = h('button', {}, t('Cancel', 'Abbrechen'));
      cancel.addEventListener('click', () => finish(null));
      return h(
        'div',
        { class: 'vdd-picker' },
        h('h2', {}, title),
        h('div', { class: 'vdd-row' }, search.input, withPlacement ? sel : null),
        search.results,
        h('div', { class: 'vdd-buttons' }, cancel),
      );
    });
  });
}

export async function moveTo(ctx: Ctx, f: DocFragment): Promise<void> {
  const p = await pickPlace(ctx, ctx.t('Move to…', 'Verschieben nach…'));
  if (p) await run(ctx, rpc.call<Plan>('vdd/planMove', { dir: f.dir, anchor: p.target.dir, placement: p.placement }));
}

export async function copyTo(ctx: Ctx, f: DocFragment): Promise<void> {
  const p = await pickPlace(ctx, ctx.t('Copy to…', 'Kopieren nach…'));
  if (p) await run(ctx, rpc.call<Plan>('vdd/planCopy', { dir: f.dir, anchor: p.target.dir, placement: p.placement }));
}

export function duplicate(ctx: Ctx, f: DocFragment): Promise<void> {
  return run(ctx, rpc.call<Plan>('vdd/planCopy', { dir: f.dir, anchor: f.dir, placement: f.depth === 0 ? 'last-child' : 'after' }));
}

// -------------------------------------------- history and changes

/** Git history and lineage of a fragment (LIN-005). */
export async function showHistory(ctx: Ctx, f: DocFragment): Promise<void> {
  const { t } = ctx;
  const [commits, lineage] = await Promise.all([
    rpc.history(f.dir).catch(() => []),
    f.urn ? rpc.call<Record<string, unknown>[]>('vdd/lineageOf', { urn: f.urn }).catch(() => []) : Promise.resolve([]),
  ]);
  const OPS: Record<string, [string, string]> = {
    split: ['split', 'geteilt'],
    merge: ['merged', 'zusammengeführt'],
    delete: ['deleted', 'gelöscht'],
    'widen-ids': ['IDs widened', 'IDs erweitert'],
    promote: ['object converted into its own fragment', 'Objekt in eigenes Fragment umgewandelt'],
    'join-table': ['table rows joined', 'Tabellenzeilen zusammengeführt'],
    'join-list': ['list items joined', 'Listenelemente zusammengeführt'],
  };
  modal((close) => {
    const list = h('div', { class: 'vdd-history' });
    if (lineage.length) list.append(h('div', { class: 'vdd-form-group-head' }, t('Lineage', 'Abstammung')));
    for (const e of lineage) {
      const op = OPS[String(e.op)] ?? [String(e.op), String(e.op)];
      list.append(h('div', { class: 'vdd-history-row' }, h('span', { class: 'vdd-hint' }, String(e.date ?? '')), ` ${t(op[0], op[1])}`, e.alias ? h('code', {}, ` ${e.alias}`) : null));
    }
    list.append(h('div', { class: 'vdd-form-group-head' }, t('Commits', 'Commits')));
    if (!commits.length) list.append(h('div', { class: 'vdd-hint' }, t('No commits (new or not under Git).', 'Keine Commits (neu oder nicht unter Git).')));
    for (const c of commits) {
      const cmp = h('button', { class: 'vdd-linkbutton' }, t('compare', 'vergleichen'));
      cmp.addEventListener('click', () => {
        close();
        openCompare(ctx, { from: { rev: c.hash }, to: 'worktree', element: f });
      });
      list.append(h('div', { class: 'vdd-history-row' }, h('span', { class: 'vdd-hint' }, `${c.date} `), h('code', {}, c.hash), ` ${c.subject} `, h('span', { class: 'vdd-hint' }, c.author), cmp));
    }
    const cancel = h('button', {}, t('Close', 'Schließen'));
    cancel.addEventListener('click', close);
    return h('div', {}, h('h2', {}, `${t('History', 'Verlauf')}: ${f.name}`), list, h('div', { class: 'vdd-buttons' }, cancel));
  });
}

// ---------------------------------------------------------------- preview

/** Redraws the open preview, if there is one. */
let redrawPreview: (() => void) | null = null;

/** Follows a build or a changed document, keeps the scroll position (PRV-001). */
export function refreshPreview(): void {
  if (document.querySelector('.vdd-preview')) redrawPreview?.();
}

/** Loads a picture as data URI; null if the host does not serve it. */
async function dataUri(src: string): Promise<string | null> {
  if (src.startsWith('data:')) return src;
  try {
    const r = await fetch(src);
    if (!r.ok) return null;
    const blob = await r.blob();
    return await new Promise((resolve) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result));
      reader.onerror = () => resolve(null);
      reader.readAsDataURL(blob);
    });
  } catch {
    return null;
  }
}

/** Read-only HTML preview of the document (PRV-001). */
export function showPreview(ctx: Ctx): void {
  const { t } = ctx;
  ctx.flush();
  const hidden = (i: number) => hiddenByView(ctx.model(), i);
  document.querySelector('.vdd-preview')?.remove();
  // Only the preview scrolls: the editor behind it would show its own scrollbars.
  document.documentElement.classList.add('vdd-preview-open');
  const closePreview = () => {
    overlay.remove();
    document.documentElement.classList.remove('vdd-preview-open');
  };
  const overlay = h('div', { class: 'vdd-preview' });
  const close = h('button', {}, t('Close preview', 'Vorschau schließen'));
  close.addEventListener('click', closePreview);
  const save = h('button', {}, t('Save as HTML…', 'Als HTML speichern…'));
  save.addEventListener('click', async () => {
    const m = ctx.model();
    // Diagrams are embedded: the build directory changes with the next build.
    const drawn = new Map<DocFragment, { src: string; outdated: boolean }>();
    for (const f of m.fragments) {
      const r = ctx.rendered(f);
      const src = r && (await dataUri(r.src));
      if (r && src) drawn.set(f, { ...r, src });
    }
    const html = exportHtml(m, { t, hidden, imageSrc: (f) => (f.objectPath ? `file:///${f.objectPath.replace(/\\/g, '/').replace(/^\//, '')}` : null), rendered: (f) => drawn.get(f) ?? null });
    if (await rpc.saveHtml(`${m.alias}.html`, html)) toast(t('HTML saved.', 'HTML gespeichert.'));
  });
  const bar = h(
    'div',
    { class: 'vdd-preview-bar' },
    h('strong', {}, t('Preview', 'Vorschau')),
    h('span', { class: 'vdd-hint' }, currentView ? ` · View ${currentView}` : '', t(' · approximates the DocDir HTML export', ' · angenähert an den DocDir-HTML-Export')),
    save,
    close,
  );
  const draw = () => renderPreview(ctx.model(), { t, hidden, imageSrc: (f) => f.objectUri ?? null, rendered: ctx.rendered });
  const { page, root, body } = previewPage();
  body.append(draw());
  overlay.append(bar, page);
  redrawPreview = () => {
    const top = overlay.scrollTop;
    body.replaceChildren(draw());
    overlay.scrollTop = top;
  };
  overlay.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') closePreview();
  });
  // Links scroll within the preview; other targets are opened by the host.
  overlay.addEventListener('click', (e) => {
    // Outside of the shadow root `e.target` is only its host.
    const a = (e.composedPath()[0] as Element).closest('a');
    if (!a) return;
    e.preventDefault();
    // VS Code's webview would open the link itself, past the offline mode.
    e.stopPropagation();
    const href = a.getAttribute('href') ?? '';
    const urn = a.getAttribute('data-urn');
    if (href.startsWith('#')) {
      const target = root.getElementById(href.slice(1));
      target?.scrollIntoView({ behavior: 'smooth', block: 'start' });
      target?.classList.add('vdd-flash');
      setTimeout(() => target?.classList.remove('vdd-flash'), 1200);
    } else if (urn) ctx.openLink(urn);
    else if (/^(https?|doors):/i.test(href)) ctx.openLink(href);
  });
  overlay.tabIndex = -1;
  document.body.append(overlay);
  overlay.focus();
}

// ------------------------------------------------------------- templates

export async function saveAsTemplate(ctx: Ctx, f: DocFragment): Promise<void> {
  const { t } = ctx;
  const name = await prompt(t('Save as template', 'Als Vorlage speichern'), t('Name of the template', 'Name der Vorlage'), f.name, t('Next', 'Weiter'), t('Cancel', 'Abbrechen'));
  if (!name?.trim()) return;
  const description = await prompt(t('Save as template', 'Als Vorlage speichern'), t('Description (optional)', 'Beschreibung (optional)'), '', t('Save', 'Speichern'), t('Cancel', 'Abbrechen'));
  if (description === null) return;
  await run(ctx, rpc.call<Plan>('vdd/planSaveTemplate', { dir: f.dir, name: name.trim(), description }));
}

// ---------------------------------------------------------------- naming

/** Converts all directory names of the document to one naming style (STR-013). */
export async function restyleNames(ctx: Ctx, f: DocFragment): Promise<void> {
  const { t } = ctx;
  const style = await new Promise<string | null>((resolve) => {
    modal((close) => {
      const done = (v: string | null) => {
        close();
        resolve(v);
      };
      const short = h('button', { class: 'vdd-primary' }, t('DocDir short forms (Ppln, AbbrvtnTbl)', 'DocDir-Kurzformen (Ppln, AbbrvtnTbl)'));
      short.addEventListener('click', () => done('short'));
      const own = h('button', {}, t("The document's predominant style", 'Vorherrschender Stil des Dokuments'));
      own.addEventListener('click', () => done(''));
      const cancel = h('button', {}, t('Cancel', 'Abbrechen'));
      cancel.addEventListener('click', () => done(null));
      return h(
        'div',
        {},
        h('h2', {}, t('Unify names', 'Namen vereinheitlichen')),
        h('p', {}, t('Directory names that deviate from the style are renamed with git mv; URNs and links stay as they are.', 'Verzeichnisnamen, die vom Stil abweichen, werden mit git mv umbenannt; URNs und Links bleiben unverändert.')),
        h('div', { class: 'vdd-buttons' }, cancel, own, short),
      );
    });
  });
  if (style === null) return;
  let result: { plan: Plan; style: string };
  try {
    result = await rpc.call('vdd/planRestyle', { dir: f.dir, style: style || null });
  } catch (e) {
    toast(String((e as Error).message ?? e), true);
    return;
  }
  const renames = result.plan.renames as [string, string][];
  if (!renames.length) {
    toast(t('All names already follow the style.', 'Alle Namen folgen bereits dem Stil.'));
    return;
  }
  const base = (p: string) => p.split(/[\\/]/).pop() ?? p;
  const list = renames.map(([a, b]) => `${base(a)} → ${base(b)}`).join('\n');
  const ok = await confirm(
    t('Unify names', 'Namen vereinheitlichen'),
    t(`${renames.length} directories will be renamed:\n${list}`, `${renames.length} Verzeichnisse werden umbenannt:\n${list}`),
    t('Rename', 'Umbenennen'),
    t('Cancel', 'Abbrechen'),
  );
  if (ok) await run(ctx, Promise.resolve(result.plan));
}

/**
 * Pre-check before a build (STR-017): a document copied into a collection is
 * missing in its flake.nix and Nix would only report a missing attribute.
 * Offers to register it; true if the build can go on.
 */
export async function ensureRegistered(ctx: Ctx): Promise<boolean> {
  const { t } = ctx;
  const m = ctx.model();
  if (!m.unregistered) return true;
  const ok = await confirm(
    t('Document not registered', 'Dokument nicht eingetragen'),
    t(
      `The document ${m.alias} is not registered in the flake.nix of its collection, so DocDir cannot build it. Register it (with the meta schemas it uses) and build?`,
      `Das Dokument ${m.alias} ist nicht in der flake.nix seiner Collection eingetragen, daher kann DocDir es nicht bauen. Eintragen (mit den verwendeten Meta-Schemata) und bauen?`,
    ),
    t('Register and build', 'Eintragen und bauen'),
    t('Cancel', 'Abbrechen'),
  );
  if (!ok) return false;
  try {
    await rpc.execute(await rpc.call<Plan>('vdd/planRegisterDocument', { dir: m.dir }));
  } catch (e) {
    toast(String((e as Error).message ?? e), true);
    return false;
  }
  return true;
}

// ------------------------------------------------------------------- menus
//
// Menus follow DocDir's terms (fragment, annotation, meta, object, placeholder)
// and show the effective shortcuts (EDT-019). The fragment menu holds only
// what concerns the fragment; document-wide actions are in the document menu.

/** Effective shortcut of an action as menu hint. */
export function key(ctx: Ctx, id: string): string | undefined {
  const k = keys.keyOf(id);
  return k ? keyLabel(k, ctx.t('en', 'de') === 'de') : undefined;
}

/** Menu "Insert": fragments, objects, tables, placeholders, annotation. */
export function insertMenuItems(ctx: Ctx, index: number): (MenuItem | null)[] {
  const { t } = ctx;
  const f = ctx.model().fragments[index];
  const root = f.depth === 0;
  return [
    root ? null : { label: t('Section after', 'Abschnitt danach'), hint: key(ctx, 'insert.sectionAfter'), run: () => void st.insertSection(ctx, f, 'after') },
    root ? null : { label: t('Text after', 'Text danach'), hint: key(ctx, 'insert.textAfter'), run: () => void st.insertText(ctx, f, 'after') },
    { label: t('Subsection inside', 'Unterabschnitt darin'), run: () => void st.insertSection(ctx, f, 'last-child') },
    { label: t('Text inside', 'Text darin'), run: () => void st.insertText(ctx, f, root ? 'first-child' : 'last-child') },
    null,
    { label: t('Image…', 'Bild…'), hint: 'object.png/svg', run: () => void st.insertImage(ctx, f, placementFor(f)) },
    {
      label: t('Diagram', 'Diagramm'),
      hint: 'object.*',
      run: () => {},
      submenu: () => diagramItems(ctx, f),
    },
    { label: t('Table…', 'Tabelle…'), hint: 'text.csv', run: () => void insertTable(ctx, f) },
    {
      label: t('Placeholder', 'Platzhalter'),
      hint: 'data-dd-placeholder',
      run: () => {},
      submenu: () => [
        ...PLACEHOLDERS.map(([, en, de, markdown]) => ({ label: t(en, de), run: () => void insert(ctx, f, placementFor(f), { kind: 'text', markdown }) })),
        { label: t('Trace table (relation-rows)…', 'Trace-Tabelle (relation-rows)…'), run: () => void insertTraceTable(ctx, f) },
      ],
    },
    null,
    { label: t('Annotation (comment)…', 'Annotation (Kommentar)…'), hint: key(ctx, 'fragment.annotate') ?? '@…', run: () => void addComment(ctx, f) },
  ];
}

/** The fragment menu (⋯ at the fragment, toolbar, Alt+E). */
export function fragmentMenuItems(ctx: Ctx, index: number): (MenuItem | null)[] {
  const { t } = ctx;
  const m = ctx.model();
  const f = m.fragments[index];
  const root = f.depth === 0;
  const sib = st.siblings(m, index);
  const pos = sib.indexOf(index);
  const convert = convertItems(ctx, index);
  // On levels with numbered IDs, up/down swap the IDs (STR-016).
  const ids = st.numberedLevel(m, index);
  const arrange: (MenuItem | null)[] = [
    pos > 0
      ? { label: ids ? t('Swap ID with previous…', 'ID mit vorheriger tauschen…') : t('Move up', 'Nach oben'), hint: key(ctx, 'move.up'), run: () => void st.move(ctx, index, -1) }
      : null,
    pos >= 0 && pos < sib.length - 1
      ? { label: ids ? t('Swap ID with next…', 'ID mit nächster tauschen…') : t('Move down', 'Nach unten'), hint: key(ctx, 'move.down'), run: () => void st.move(ctx, index, 1) }
      : null,
    pos > 0 ? { label: t('Indent', 'Einrücken'), hint: key(ctx, 'move.indent'), run: () => void st.nest(ctx, index, true) } : null,
    f.depth > 1 ? { label: t('Outdent', 'Ausrücken'), hint: key(ctx, 'move.outdent'), run: () => void st.nest(ctx, index, false) } : null,
    null,
    root ? null : { label: t('Move to…', 'Verschieben nach…'), tip: t('also to other documents', 'auch in andere Dokumente'), run: () => void moveTo(ctx, f) },
    { label: t('Copy to…', 'Kopieren nach…'), run: () => void copyTo(ctx, f) },
    root ? null : { label: t('Duplicate', 'Duplizieren'), hint: key(ctx, 'fragment.duplicate'), run: () => void duplicate(ctx, f) },
    null,
    st.numberedLevel(m, index) ? { label: t('Widen IDs of this level…', 'IDs der Ebene erweitern…'), run: () => void st.widenIds(ctx, f) } : null,
    null,
    {
      label: t('Save as fragment type…', 'Als Fragmenttyp speichern…'),
      tip: t('offered in the create dialog (.vdd/types)', 'im Anlege-Dialog wählbar (.vdd/types)'),
      run: () => void saveAsType(ctx, f, (plan) => run(ctx, plan)),
    },
  ];
  const source =
    f.content.kind === 'markdown'
      ? ctx.isSource(index)
        ? t('Edit visually', 'Visuell bearbeiten')
        : t('Edit source', 'Quelltext bearbeiten')
      : t('Open source', 'Quelltext öffnen');
  return [
    { label: t('Insert', 'Einfügen'), hint: key(ctx, 'insert.menu'), run: () => {}, submenu: () => insertMenuItems(ctx, index) },
    { label: t('Arrange', 'Anordnen'), run: () => {}, submenu: () => arrange },
    convert.length ? { label: t('Convert', 'Umwandeln'), run: () => {}, submenu: () => convert } : null,
    null,
    { label: t('Meta and relations…', 'Meta und Relationen…'), hint: key(ctx, 'fragment.meta') ?? 'meta.yaml', run: () => void metaForm(ctx, f) },
    f.annotations.length
      ? { label: t(`Annotations (${f.annotations.length})…`, `Annotationen (${f.annotations.length})…`), run: () => showAnnotations(ctx, f) }
      : { label: t('Add annotation…', 'Annotation hinzufügen…'), hint: key(ctx, 'fragment.annotate'), run: () => void addComment(ctx, f) },
    { label: source, hint: key(ctx, 'fragment.source') ?? f.contentFile ?? undefined, run: () => ctx.toggleSource(index) },
    { label: 'Traceability', run: () => {}, submenu: () => trace.traceItems(ctx, f).slice(0, 2) },
    {
      label: 'Git',
      run: () => {},
      submenu: () => [
        { label: t('History…', 'Verlauf…'), run: () => void showHistory(ctx, f) },
        { label: t('Changes since last commit…', 'Änderungen seit letztem Commit…'), run: () => openCompare(ctx, { from: { rev: 'HEAD' }, to: 'worktree', element: f }) },
      ],
    },
    null,
    root ? null : { label: t('Delete…', 'Löschen…'), danger: true, run: () => void st.remove(ctx, f) },
  ];
}

/** Document-wide actions (toolbar "Document", Alt+D). */
export function documentMenuItems(ctx: Ctx, extras: { views: MenuItem[]; build: MenuItem[]; layout: MenuItem[]; showKeys: () => void }): (MenuItem | null)[] {
  const { t } = ctx;
  const m = ctx.model();
  const root = m.fragments[0];
  return [
    { label: t('Meta of the document…', 'Meta des Dokuments…'), hint: t('meta.yaml, schemas', 'meta.yaml, Schemata'), run: () => void metaForm(ctx, root) },
    { label: t('List view (e.g. requirements)', 'Listenansicht (z. B. Anforderungen)'), run: () => listView(ctx) },
    extras.views.length ? { label: t('Filter by view', 'Nach View filtern'), hint: currentView ?? undefined, run: () => {}, submenu: () => extras.views } : null,
    { label: t('Unify names…', 'Namen vereinheitlichen…'), tip: t('directory names', 'Verzeichnisnamen'), run: () => void restyleNames(ctx, root) },
    { label: t('Save as template…', 'Als Vorlage speichern…'), run: () => void saveAsTemplate(ctx, root) },
    null,
    { label: t('Preview', 'Vorschau'), hint: key(ctx, 'preview'), run: () => showPreview(ctx) },
    { label: t('DocDir HTML view', 'DocDir-HTML-Ansicht'), hint: key(ctx, 'docdir.view'), run: () => ctx.showDocDir(null) },
    { label: t('Compare changes…', 'Änderungen vergleichen…'), hint: key(ctx, 'compare'), tip: t('between two Git states', 'zwischen zwei Git-Ständen'), run: () => openCompare(ctx) },
    { label: t('Check document…', 'Dokument prüfen…'), tip: t('problems of this or all documents', 'Probleme in diesem oder allen Dokumenten'), run: () => openCheck(ctx) },
    { label: t('DocDir build', 'DocDir-Build'), hint: key(ctx, 'build.menu'), run: () => {}, submenu: () => extras.build },
    null,
    ...extras.layout,
    null,
    { label: t('Keyboard shortcuts…', 'Tastenkürzel…'), hint: key(ctx, 'keys.help'), run: () => extras.showKeys() },
  ];
}

/** Overview of the shortcuts with their effective keys and conflicts (EDT-019). */
export function showKeys(ctx: Ctx, customize: () => void): void {
  const { t } = ctx;
  const de = t('en', 'de') === 'de';
  modal((close) => {
    const table = h('table', { class: 'vdd-keys' });
    const clash = new Set(keys.conflicts().flat());
    for (const a of keys.ACTIONS) {
      const k = keys.keyOf(a.id);
      const changed = k !== a.key;
      table.append(
        h(
          'tr',
          { class: clash.has(a.id) ? 'vdd-key-conflict' : '' },
          h('td', {}, de ? a.de : a.en),
          h('td', {}, h('kbd', {}, k ? keyLabel(k, de) : '–'), changed ? h('span', { class: 'vdd-hint' }, t(' (own)', ' (eigene)')) : null),
          h('td', { class: 'vdd-hint' }, a.id),
        ),
      );
    }
    const custom = h('button', {}, t('Customize…', 'Anpassen…'));
    custom.addEventListener('click', () => {
      close();
      customize();
    });
    const ok = h('button', { class: 'vdd-primary' }, t('Close', 'Schließen'));
    ok.addEventListener('click', close);
    return h(
      'div',
      { class: 'vdd-keys-dialog' },
      h('h2', {}, t('Keyboard shortcuts', 'Tastenkürzel')),
      clash.size ? h('p', { class: 'vdd-error' }, t('Highlighted shortcuts collide.', 'Markierte Tastenkürzel überschneiden sich.')) : null,
      table,
      h('p', { class: 'vdd-hint' }, t('Own keys in the setting visualdocdir.editor.keybindings, e.g. "insert.textAfter": "Alt+Enter"; "" removes a key.', 'Eigene Belegung in der Einstellung visualdocdir.editor.keybindings, z. B. "insert.textAfter": "Alt+Enter"; "" entfernt eine Taste.')),
      h('div', { class: 'vdd-buttons' }, custom, ok),
    );
  });
}
