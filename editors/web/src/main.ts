// Visual editor for one DocDir article (EDT-001, EDT-003, REF-001/002/005).
//
// The host (VS Code, JetBrains, standalone app) sends the document model of
// the language server; edits are sent back per fragment as Markdown.

import { baseKeymap, toggleMark } from 'prosemirror-commands';
import { closeHistory, history, redo, undo, undoDepth } from 'prosemirror-history';
import { keymap } from 'prosemirror-keymap';
import { Fragment as PMFragment, MarkType, Node as PMNode } from 'prosemirror-model';
import { Command, EditorState, Plugin, TextSelection, Transaction } from 'prosemirror-state';
import { EditorView, NodeView } from 'prosemirror-view';

import { blocksToMarkdown, markdownToBlocks, Originals } from './convert';
import { h, menu, MenuItem, modal, toast } from './dialog';
import * as compare from './compare';
import * as features from './features';
import { editHtmlTable, editTable, findHtmlTable, parseCsv, parseMarkdownTable, serializeMarkdownTable } from './tables';
import { commentInfo, NavPane, nextComment } from './nav';
import { parse, serializeBody } from './markdown';
import { isPicture, objectType, setObjectTypes } from './objects';
import { pickTarget } from './picker';
import { isObject, objectAt, Parts, promoteObject } from './promote';
import { hasUnsavedText, InfoPanel } from './infopanel';
import { LayoutManager } from './layout';
import * as rpc from './rpc';
import { addDefs, clipboard } from './clipboard';
import { schema } from './schema';
import * as structure from './structure';
import { jiraToDom } from './jira';
import * as keyTable from './keys';
import { inList, listTyping, toggleList } from './lists';
import { textKeymap } from './textkeys';
import * as trace from './trace';
import { Toolbar, ToolList } from './toolbar';
import type { DocFragment, DocLink, DocumentModel, Host, HostMessage, FragmentNumber } from './types';

declare function acquireVsCodeApi(): { postMessage(msg: unknown): void };
declare global {
  interface Window {
    vddHost?: Host;
  }
}

/** Bridge to the embedding application. */
const host: Host =
  window.vddHost ??
  (() => {
    const api = acquireVsCodeApi();
    return {
      post: (msg) => api.postMessage(msg),
      onMessage: (cb) => window.addEventListener('message', (e) => cb(e.data as HostMessage)),
    };
  })();

// ------------------------------------------------------------------ state

let model: DocumentModel | null = null;
let lang = 'en';
let originals: Originals = new Map();
let view: EditorView | null = null;
/** Fragment indices with unsaved edits. */
const dirty = new Set<number>();
let saveTimer: ReturnType<typeof setTimeout> | undefined;

const t = (en: string, de: string) => (lang.startsWith('de') ? de : en);

const KIND_LABEL: Record<string, [string, string]> = {
  document: ['Document', 'Dokument'],
  section: ['Section', 'Abschnitt'],
  text: ['Text', 'Text'],
  figure: ['Figure', 'Abbildung'],
  image: ['Image', 'Bild'],
  diagram: ['Diagram', 'Diagramm'],
  table: ['Table', 'Tabelle'],
  'table-row': ['Table row', 'Tabellenzeile'],
  'list-item': ['List item', 'Listenelement'],
  reference: ['Reference', 'Referenz'],
  generated: ['Generated', 'Generiert'],
  unknown: ['Unknown', 'Unbekannt'],
};

const RAW_LABEL: Record<string, [string, string]> = {
  html: ['HTML', 'HTML'],
  placeholder: ['DocDir placeholder', 'DocDir-Platzhalter'],
  table: ['Table (source)', 'Tabelle (Quelltext)'],
  include: ['File inclusion', 'Dateieinbindung'],
  deflist: ['Definition list', 'Definitionsliste'],
  quote: ['Quote', 'Zitat'],
  indented: ['Indented code', 'Eingerückter Code'],
  rule: ['Horizontal rule', 'Trennlinie'],
  'nested-list': ['Nested list (source)', 'Verschachtelte Liste (Quelltext)'],
  blank: ['', ''],
  unsupported: ['Source', 'Quelltext'],
  source: ['Markdown source', 'Markdown-Quelltext'],
};

function kindLabel(kind: string): string {
  const l = KIND_LABEL[kind] ?? [kind, kind];
  return t(l[0], l[1]);
}

function numberLabel(n: FragmentNumber | null): string {
  if (!n) return '';
  switch (n.kind) {
    case 'section':
      return n.number;
    case 'figure':
      return `${t('Figure', 'Abbildung')} ${n.number}`;
    case 'table':
      return `${t('Table', 'Tabelle')} ${n.number}`;
    default:
      return '';
  }
}

// ---------------------------------------------------------------- links

/** The model link for a reference label or href in fragment `index`. */
function findLink(index: number, ref: string | null, href: string | null): DocLink | undefined {
  const f = model?.fragments[index];
  if (!f) return undefined;
  if (ref) return f.links.find((l) => l.label?.toLowerCase() === ref.toLowerCase() && l.kind === 'text');
  if (href) return f.links.find((l) => l.raw === href || href.startsWith(l.raw));
  return undefined;
}

function linkTitle(l: DocLink | undefined, fallback: string): string {
  if (!l) return fallback;
  if (!l.resolved) return t(`Target not found: ${l.targetUrn}`, `Ziel nicht gefunden: ${l.targetUrn}`);
  const parts = [l.targetLabel, l.targetName, l.rel ? `(${l.rel})` : ''].filter(Boolean);
  return parts.join(' ');
}

function fragmentIndexOf(el: Element | null): number {
  const s = el?.closest('[data-index]');
  return s ? Number(s.getAttribute('data-index')) : -1;
}

/** Lists the sources of links pointing to `f` (REF-006); a click jumps there. */
function showIncoming(f: DocFragment, anchor: HTMLElement) {
  const kindName: Record<string, string> = {
    text: t('Link', 'Link'),
    relation: t('Relation', 'Relation'),
    reference: t('Inclusion', 'Einbindung'),
    implicit: t('Implicit link', 'Impliziter Link'),
  };
  const filterItem = {
    label: t('Filter…', 'Filtern…'),
    tip: t('by relation, type, document', 'nach Relation, Typ, Dokument'),
    run: () => trace.showBacklinks(ctx, f, (l) => {
      if (l.sameArticle && l.fromUrn) follow({ targetUrn: l.fromUrn } as DocLink);
      else host.post({ type: 'openFile', dir: l.fromDir, file: l.file, line: l.line });
    }),
  };
  menu(
    anchor,
    [filterItem, null, ...f.incomingLinks.map((l) => ({
      label: l.fromName,
      hint: `${kindName[l.kind] ?? l.kind}${l.rel ? ` (${l.rel})` : ''} · ${l.fromAliasPath}`,
      run: () => {
        if (l.sameArticle && l.fromUrn) follow({ targetUrn: l.fromUrn } as DocLink);
        else host.post({ type: 'openFile', dir: l.fromDir, file: l.file, line: l.line });
      },
    }))],
  );
}

/** Follows a link: scroll within the document or ask the host to open it. */
function follow(l: DocLink) {
  const target = model?.fragments.findIndex((f) => f.urn === l.targetUrn) ?? -1;
  if (target >= 0) {
    const el = document.querySelector(`[data-index="${target}"]`);
    el?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    el?.classList.add('vdd-flash');
    setTimeout(() => el?.classList.remove('vdd-flash'), 1200);
  } else {
    host.post({ type: 'openUrn', urn: l.targetUrn });
  }
}

// ------------------------------------------------------------ node views

class FragmentView implements NodeView {
  dom: HTMLElement;
  contentDOM: HTMLElement;

  constructor(node: PMNode) {
    const f = model!.fragments[node.attrs.index];
    this.dom = document.createElement('section');
    this.dom.className = `vdd-fragment vdd-kind-${f.kind}${f.classes.includes('prelim') ? ' vdd-prelim' : ''}`;
    this.dom.setAttribute('data-index', String(node.attrs.index));
    this.dom.setAttribute('data-level', String(Math.min(6, f.depth + 1))); // of its `#` heading

    this.contentDOM = document.createElement('div');
    this.contentDOM.className = 'vdd-content';
    this.dom.append(this.contentDOM);
    fillFrame(this.dom, node.attrs.index);
    applyMarkers(this.dom, node.attrs.index);
  }

  ignoreMutation(m: MutationRecord | { type: 'selection'; target: Node }) {
    return !this.contentDOM.contains(m.target);
  }

  /**
   * Clicks in the margin (⋯ menu, badges, chips) are not editor clicks:
   * ProseMirror would otherwise put the cursor at the start of the fragment,
   * and "Split here" would no longer know where to split (STR-007).
   */
  stopEvent(e: Event) {
    const target = e.target instanceof Element ? e.target : e.target instanceof Node ? e.target.parentElement : null;
    return !!target && !this.contentDOM.contains(target) && !!target.closest('.vdd-margin, .vdd-annotation-banner');
  }
}

/**
 * What stands around the content of a fragment: number, alias, counters and
 * menu in the margin, errors of annotations above the text. Drawn again when
 * the model changes.
 */
function fillFrame(dom: HTMLElement, index: number) {
  const f = model!.fragments[index];
  dom.classList.toggle('vdd-prelim', f.classes.includes('prelim'));
  dom.querySelector(':scope > .vdd-margin')?.remove();
  dom.querySelector(':scope > .vdd-annotation-banner')?.remove();
  const margin = document.createElement('div');
  margin.className = 'vdd-margin';
  margin.contentEditable = 'false';
  const num = numberLabel(f.number);
  margin.innerHTML = '';
  if (num) margin.append(el('span', 'vdd-number', num));
  margin.append(el('span', 'vdd-alias', f.alias));
  if (f.incoming > 0) {
    const b = el('button', 'vdd-incoming', `⇠ ${f.incoming}`);
    b.title = t(`${f.incoming} incoming links – who references this?`, `${f.incoming} eingehende Links – wer verweist hierauf?`);
    b.addEventListener('click', () => showIncoming(f, b));
    margin.append(b);
  }
  // Source code referencing the fragment in comments (TRC-006).
  if (f.codeRefs?.length) {
    const b = el('button', 'vdd-code-refs', `</> ${f.codeRefs.length}`);
    b.title = t(`${f.codeRefs.length} code locations reference this fragment`, `${f.codeRefs.length} Code-Stellen verweisen auf dieses Fragment`);
    b.addEventListener('click', () =>
      menu(
        b,
        f.codeRefs.map((r) => {
          const cut = Math.max(r.path.lastIndexOf('/'), r.path.lastIndexOf('\\'));
          return {
            label: `${r.path.slice(cut + 1)}:${r.line + 1}`,
            hint: `${r.rel ?? ''} · ${r.text}`.slice(0, 80),
            run: () => host.post({ type: 'openFile', dir: r.path.slice(0, cut), file: r.path.slice(cut + 1), line: r.line }),
          };
        }),
      ),
    );
    margin.append(b);
  }
  // Comments and build annotations (EDT-011).
  if (f.annotations.length) {
    const level = features.annotationLevel(f.annotations);
    const b = el('button', `vdd-annotation-badge vdd-sev-${level}`, `💬 ${f.annotations.length}`);
    b.title = f.annotations.map((a) => `${commentInfo(t, a)}${a.severity ? ` (${a.severity})` : ''}: ${a.text.trim().split('\n')[0]}`).join('\n');
    b.addEventListener('click', () => features.showAnnotations(ctx, f));
    margin.append(b);
  }
  // Views the fragment belongs to (EDT-014).
  if (f.views.length) margin.append(el('span', 'vdd-views', f.views.join(' · ')));
  // Relations per type (TRC-007).
  const chips = trace.relationChips(ctx, f);
  if (chips) margin.append(chips);
  margin.title = `${kindLabel(f.kind)} · ${f.aliasPath}`;
  margin.addEventListener('click', (e) => {
    if ((e.target as Element).closest('button')) return;
    openSource(f);
  });
  // Buttons keep the editor's focus and cursor, like the toolbar.
  margin.addEventListener('mousedown', (e) => {
    if ((e.target as Element).closest('button')) e.preventDefault();
  });
  if (f.yamlSource) margin.append(el('span', 'vdd-views', 'YAML'));
  // Imported content (IMP-004): key and status of the issue, link to the source.
  if (f.imported) {
    const key = typeof f.meta.shortName === 'string' ? f.meta.shortName : '';
    const status = typeof f.meta['jira:status'] === 'string' ? f.meta['jira:status'] : '';
    if (key || status) margin.append(el('span', 'vdd-views', [key, status].filter(Boolean).join(' · ')));
  }
  if (f.origin) margin.append(originButton(f.origin));
  if (!f.imported) {
    const menuButton = el('button', 'vdd-menu-button', '⋯');
    menuButton.title = t('Fragment: insert, arrange, meta, delete…', 'Fragment: einfügen, anordnen, Meta, löschen…');
    menuButton.addEventListener('click', () => menu(menuButton, features.fragmentMenuItems(ctx, index)));
    margin.prepend(menuButton);
  }
  dom.prepend(margin);

  // DocDir shows errors of build annotations above the content.
  const severe = f.annotations.filter((a) => a.severity === 'err' || a.severity === 'crit');
  if (severe.length) {
    const banner = el('div', 'vdd-annotation-banner');
    banner.contentEditable = 'false';
    severe.forEach((a) => banner.append(el('div', '', `${a.severity}: ${a.text.replace(/<[^>]+>/g, '').trim()}`)));
    margin.after(banner);
  }
}

function el(tag: string, cls: string, text?: string): HTMLElement {
  const e = document.createElement(tag);
  e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

/** Removes scripts and event handlers from author HTML before display. */
function sanitize(html: string): DocumentFragment {
  const tpl = document.createElement('template');
  tpl.innerHTML = html;
  tpl.content.querySelectorAll('script, iframe, object, embed, link, style').forEach((n) => n.remove());
  tpl.content.querySelectorAll('*').forEach((n) => {
    for (const a of Array.from(n.attributes)) if (a.name.startsWith('on') || /javascript:/i.test(a.value)) n.removeAttribute(a.name);
    const ph = n.getAttribute('data-dd-placeholder');
    if (ph) {
      n.classList.add('vdd-placeholder');
      n.setAttribute('data-label', `${t('generated by DocDir', 'von DocDir erzeugt')}: ${ph}`);
    }
  });
  return tpl.content;
}

function csvTable(src: string, rowOnly: boolean): HTMLElement {
  const parsed = parseCsv(rowOnly ? `x\n${src}` : src);
  const rows = rowOnly ? parsed.rows : [parsed.header, ...parsed.rows];
  const table = document.createElement('table');
  if (parsed.caption) table.append(el('caption', '', parsed.caption));
  rows.forEach((r, i) => {
    const tr = document.createElement('tr');
    r.forEach((c) => tr.append(el(i === 0 && !rowOnly ? 'th' : 'td', '', c.trim())));
    table.append(tr);
  });
  return table;
}

/** Opens the source of imported content (Jira issue) in the browser (IMP-004). */
function originButton(url: string): HTMLElement {
  const b = el('button', 'vdd-origin', /^doors:/i.test(url) ? '↗ DOORS' : /\/browse\//.test(url) ? '↗ Jira' : '↗');
  b.title = t(`Open the source: ${url}`, `Quelle öffnen: ${url}`);
  b.addEventListener('click', (e) => {
    e.stopPropagation();
    host.post({ type: 'openOrigin', url });
  });
  return b;
}

function actionButton(label: string, run: () => void): HTMLElement {
  const b = el('button', 'vdd-action', label);
  b.addEventListener('mousedown', (e) => e.preventDefault());
  b.addEventListener('click', (e) => {
    e.stopPropagation();
    run();
  });
  return b;
}

/** Output of the last DocDir build (EDT-008, CHK-002). */
let rendered: { available: boolean; time: string | number | null; objects: Record<string, string> } = { available: false, time: null, objects: {} };
let buildMessages: Record<string, { message: string; severity: string }[]> = {};
/** Diagrams edited since the last build. */
const editedSinceBuild = new Set<string>();

/** Picture of a diagram drawn by DocDir, for the editor and the preview. */
function renderedObject(f: DocFragment): { src: string; outdated: boolean } | null {
  const src = f.urn ? rendered.objects[f.urn] : undefined;
  return src ? { src, outdated: editedSinceBuild.has(f.urn!) } : null;
}

/** Rendered image of a diagram from the last HTML build, or a hint. */
function fillDiagramPreview(side: HTMLElement, f: DocFragment, ext: string) {
  side.textContent = '';
  const drawn = renderedObject(f);
  const name = objectType(ext)?.name ?? ext;
  if (drawn) {
    const img = document.createElement('img');
    img.src = drawn.src;
    img.alt = f.name;
    side.append(img);
    const when = rendered.time ? new Date(rendered.time).toLocaleString() : '';
    side.append(el('div', 'vdd-note', `${name} · ${t(`rendered by the DocDir build ${when}`, `gerendert vom DocDir-Build ${when}`)}`));
    if (drawn.outdated) {
      side.append(el('div', 'vdd-note vdd-stale', t('Source changed since – build again to update.', 'Quelltext seitdem geändert – neu bauen zum Aktualisieren.')));
    }
  } else {
    side.append(el('div', 'vdd-note', `${name} · ${t('no rendering yet', 'noch keine Darstellung')}`));
  }
  side.append(actionButton(t('Build HTML', 'HTML bauen'), () => buildStage('html')));
}

/** Source of a diagram object, saved while typing (EDT-008). */
function diagramEditor(f: DocFragment, ext: string): HTMLElement {
  const box = el('div', 'vdd-diagram');
  const area = document.createElement('textarea');
  area.className = 'vdd-diagram-source';
  area.spellcheck = false;
  area.value = f.objectSource ?? '';
  area.rows = Math.min(30, Math.max(4, area.value.split('\n').length + 1));
  let timer: ReturnType<typeof setTimeout> | undefined;
  area.addEventListener('input', () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const text = area.value.endsWith('\n') ? area.value : area.value + '\n';
      if (text === f.objectSource) return;
      host.post({ type: 'save', dir: f.dir, file: f.contentFile ?? `object.${ext}`, text });
      f.objectSource = text;
      if (f.urn && !editedSinceBuild.has(f.urn)) {
        editedSinceBuild.add(f.urn);
        fillDiagramPreview(side, f, ext);
      }
    }, 600);
  });
  const side = el('div', 'vdd-diagram-preview');
  side.setAttribute('data-urn', f.urn ?? '');
  side.setAttribute('data-ext', ext);
  fillDiagramPreview(side, f, ext);
  box.append(area, side);
  return box;
}

/** Shows the expected content of DocDir placeholders (EDT-010). */
function fillPlaceholders(root: ParentNode, f: DocFragment) {
  const pending = [...f.placeholders];
  root.querySelectorAll<HTMLElement>('[data-dd-placeholder]').forEach((ph) => {
    const kind = ph.getAttribute('data-dd-placeholder') ?? '';
    const i = pending.findIndex((p) => p.kind === kind);
    if (i < 0 || kind === 'subfragments') return;
    const rows = pending.splice(i, 1)[0].rows;
    if (!rows.length) {
      ph.setAttribute('data-label', t(`generated by DocDir: ${kind} (currently empty)`, `von DocDir erzeugt: ${kind} (derzeit leer)`));
      return;
    }
    ph.setAttribute('data-label', t(`expected content of ${kind}`, `voraussichtlicher Inhalt: ${kind}`));
    if (ph.tagName === 'TBODY') {
      rows.slice(0, 100).forEach((r) => {
        const tr = document.createElement('tr');
        tr.className = 'vdd-expected';
        r.forEach((c) => tr.append(el('td', '', c)));
        ph.append(tr);
      });
    } else {
      const ul = el('ul', 'vdd-expected');
      rows.slice(0, 100).forEach((r) => ul.append(el('li', '', r.filter(Boolean).join(' – '))));
      ph.append(ul);
    }
  });
}

/** Git state (COL-002) and view filter (EDT-014) of a rendered fragment. */
function applyMarkers(dom: HTMLElement, index: number) {
  const f = model?.fragments[index];
  if (!f) return;
  const g = features.gitOf(f.dir);
  dom.classList.toggle('vdd-cursor', index === marked);
  dom.classList.toggle('vdd-git-new', g === 'new');
  dom.classList.toggle('vdd-git-modified', g === 'modified');
  if (g) dom.setAttribute('data-git', g === 'new' ? t('new', 'neu') : t('changed', 'geändert'));
  else dom.removeAttribute('data-git');
  dom.classList.toggle('vdd-view-hidden', features.hiddenByView(model!, index));
  // Messages of the last DocDir build (CHK-002).
  dom.querySelector(':scope > .vdd-build-banner:not(.vdd-text-banner, .vdd-docdir-banner, .vdd-suggestion)')?.remove();
  const msgs = f.urn ? buildMessages[f.urn] : undefined;
  if (msgs?.length) {
    const severe = msgs.some((m) => /^(err|error|crit|alert|emerg)$/.test(m.severity));
    const banner = el('div', `vdd-build-banner${severe ? ' vdd-build-error' : ''}`);
    banner.contentEditable = 'false';
    msgs.forEach((m) => banner.append(el('div', '', `${m.severity}: ${m.message}`)));
    dom.querySelector(':scope > .vdd-content')?.before(banner);
  }
  // Tables and Markdown DocDir refuses or reads differently (CHK-004, CHK-006).
  dom.querySelector(':scope > .vdd-text-banner')?.remove();
  if (f.textProblems?.length) {
    const banner = el('div', `vdd-build-banner vdd-text-banner${f.textProblems.some((p) => p.severity === 'error') ? ' vdd-build-error' : ''}`);
    banner.contentEditable = 'false';
    const prefix = (code: string) => (/^(csv-|table-(pipe|columns))/.test(code) ? `${t('Table', 'Tabelle')}: ` : '');
    for (const m of new Set(f.textProblems.map((p) => prefix(p.code) + p.message))) banner.append(el('div', '', m));
    if (f.textRepair && !f.imported) banner.append(actionButton(t('Repair', 'Reparieren'), () => void features.repairText(ctx, f)));
    dom.querySelector(':scope > .vdd-content')?.before(banner);
  }
  // Suggestions, one box per rule (CHK-007).
  dom.querySelectorAll(':scope > .vdd-suggestion').forEach((e) => e.remove());
  for (const code of f.imported ? [] : new Set(f.suggestions?.map((s) => s.code))) {
    const list = f.suggestions!.filter((s) => s.code === code);
    const banner = el('div', 'vdd-build-banner vdd-suggestion');
    banner.contentEditable = 'false';
    for (const m of new Set(list.map((s) => s.message))) banner.append(el('div', '', m));
    // The index may have changed since the box was drawn.
    const at = () => model!.fragments.findIndex((x) => x.dir === f.dir);
    const solve: Record<string, [string, () => void]> = {
      'id-unlinked': [t('Link', 'Verlinken'), () => void features.suggestion(ctx, f, code, 'link')],
      'object-inline': [t('Into its own fragment…', 'In eigenes Fragment…'), () => void features.promoteFirst(ctx, at())],
      'text-long': [t('Split…', 'Teilen…'), () => features.splitLong(ctx, at())],
    };
    if (solve[code] && list.some((s) => s.fix)) banner.append(actionButton(...solve[code]));
    banner.append(
      actionButton(t('Hide here', 'Hier ausblenden'), () => void features.suggestion(ctx, f, code, 'ignore')),
      actionButton(t('Switch rule off', 'Regel abschalten'), () => void features.suggestion(ctx, f, code, 'off')),
    );
    dom.querySelector(':scope > .vdd-content')?.before(banner);
  }
  // Diagrams the DocDir of the document does not draw (CHK-005).
  dom.querySelector(':scope > .vdd-docdir-banner')?.remove();
  if (f.docdirProblem) {
    const banner = el('div', 'vdd-build-banner vdd-docdir-banner', f.docdirProblem.message);
    banner.contentEditable = 'false';
    dom.querySelector(':scope > .vdd-content')?.before(banner);
  }
}

/** Re-renders diagram previews after a build. */
function refreshDiagramPreviews() {
  document.querySelectorAll<HTMLElement>('.vdd-diagram-preview[data-urn]').forEach((side) => {
    const urn = side.getAttribute('data-urn');
    const f = model?.fragments.find((x) => x.urn === urn);
    if (f) fillDiagramPreview(side, f, side.getAttribute('data-ext') ?? '');
  });
}

function refreshMarkers() {
  document.querySelectorAll<HTMLElement>('#editor [data-index]').forEach((e) => applyMarkers(e, Number(e.getAttribute('data-index'))));
  nav?.render();
}

/** Opens the file a fragment is edited in (its content file or fragment.yaml). */
function openSource(f: DocFragment) {
  if (f.yamlSource) {
    const cut = Math.max(f.yamlSource.lastIndexOf('/'), f.yamlSource.lastIndexOf('\\'));
    host.post({ type: 'openFile', dir: f.yamlSource.slice(0, cut), file: f.yamlSource.slice(cut + 1) });
  } else host.post({ type: 'openFile', dir: f.dir, file: f.contentFile ?? 'name.txt' });
}

class ForeignView implements NodeView {
  dom: HTMLElement;

  constructor(node: PMNode) {
    const f = model!.fragments[node.attrs.index];
    this.dom = el('div', `vdd-foreign vdd-foreign-${f.kind}`);
    this.dom.contentEditable = 'false';
    const src = f.source ?? '';
    // Imported (Jira, IMP-004): read only, replaced by the next import.
    if (f.imported && f.content.kind !== 'object') {
      const box = el('div', 'vdd-reference vdd-imported');
      if (f.origin) {
        const head = el('div', 'vdd-reference-head');
        head.append(el('span', 'vdd-note', t('Imported – read only. ', 'Importiert – schreibgeschützt. ')));
        const doors = /^doors:/i.test(f.origin);
        head.append(actionButton(doors ? t('Open in DOORS', 'In DOORS öffnen') : t('Open in Jira', 'In Jira öffnen'), () => host.post({ type: 'openOrigin', url: f.origin! })));
        box.append(head);
      }
      if (f.content.kind === 'jira') box.append(jiraToDom(src));
      // DOORS headings arrive as HTML in text.md (DocDir's import-doors).
      else if (/^\s*</.test(src)) box.append(sanitize(src));
      else if (src.trim()) box.append(el('div', 'vdd-reference-text', src.trim()));
      this.dom.append(box);
      return;
    }
    // Defined in a fragment.yaml (STR-009): shown read only.
    if (f.yamlSource && f.content.kind !== 'object') {
      const box = el('div', 'vdd-reference');
      const head = el('div', 'vdd-reference-head');
      head.append(el('span', 'vdd-note', t('Defined in fragment.yaml – edit it there. ', 'Definiert in fragment.yaml – dort bearbeiten. ')));
      head.append(actionButton(t('Open fragment.yaml', 'fragment.yaml öffnen'), () => openSource(f)));
      box.append(head);
      if (src.trim()) box.append(el('div', 'vdd-reference-text', src.trim()));
      this.dom.append(box);
      return;
    }
    switch (f.content.kind) {
      case 'object': {
        const ext = f.content.ext;
        if (objectType(ext)?.class === 'image' && f.objectUri) {
          if (!isPicture(ext)) {
            this.dom.append(el('div', 'vdd-note', `${objectType(ext)!.name}: ${f.contentFile}`));
          } else {
            const img = document.createElement('img');
            img.src = f.objectUri;
            img.alt = f.name;
            this.dom.append(img);
          }
        } else {
          // Diagram source, edited in place (EDT-008).
          this.dom.append(diagramEditor(f, ext));
        }
        break;
      }
      case 'html':
        this.dom.append(sanitize(src));
        fillPlaceholders(this.dom, f);
        if (f.source?.includes('data-dd-placeholder="subfragments"') && model!.fragments.some((c) => c.kind === 'table-row' && c.relPath.startsWith(f.relPath + '/'))) {
          this.dom.append(actionButton(t('Edit table…', 'Tabelle bearbeiten…'), () => void features.editTableOf(ctx, f)));
        } else if (findHtmlTable(src)) {
          // HTML tables with merged cells (EDT-006).
          this.dom.append(actionButton(t('Edit table…', 'Tabelle bearbeiten…'), () => void features.editHtmlTableOf(ctx, f)));
        }
        break;
      case 'csv':
      case 'csv-row':
        this.dom.append(csvTable(src, f.content.kind === 'csv-row'));
        if (f.content.kind === 'csv') this.dom.append(actionButton(t('Edit table…', 'Tabelle bearbeiten…'), () => void features.editTableOf(ctx, f)));
        break;
      case 'reference': {
        // Included content, read only, with source and view (REF-007).
        const r = f.reference;
        const box = el('div', 'vdd-reference');
        const head = el('div', 'vdd-reference-head');
        head.append(el('span', 'vdd-note', t('Included from ', 'Eingebunden aus: ')));
        const a = el('a', r?.resolved ? 'vdd-link' : 'vdd-link vdd-broken', r?.targetName ?? r?.targetUrn ?? '?');
        a.title = t('Go to the source', 'Zur Quelle springen');
        a.addEventListener('click', () => r && follow({ targetUrn: r.targetUrn } as DocLink));
        head.append(a);
        if (r?.view) head.append(el('span', 'vdd-note', ` · View ${r.view}`));
        box.append(head);
        if (r?.text) box.append(el('div', 'vdd-reference-text', r.text.trim()));
        else if (r && !r.resolved) box.append(el('div', 'vdd-note vdd-error', t('Target not found', 'Ziel nicht gefunden')));
        this.dom.append(box);
        break;
      }
      case 'generated':
        this.dom.append(el('div', 'vdd-note', t('Generated by custom build rules', 'Von eigenen Build-Regeln erzeugt')));
        break;
      default:
        if (src) this.dom.append(el('pre', 'vdd-diagram-source', src));
        else this.dom.append(el('div', 'vdd-note vdd-error', t('No content', 'Kein Inhalt')));
    }
  }

  stopEvent() {
    return true;
  }
}

class RefDefsView implements NodeView {
  dom: HTMLElement;

  constructor(node: PMNode, view: EditorView, getPos: () => number | undefined) {
    this.dom = el('div', 'vdd-refdefs');
    this.dom.contentEditable = 'false';
    const pos = getPos();
    const index = pos === undefined ? -1 : view.state.doc.resolve(pos).node(1).attrs.index;
    for (const d of node.attrs.defs as { label: string; url: string }[]) {
      const row = el('div', 'vdd-refdef');
      row.append(el('span', 'vdd-ref-label', `[${d.label}]`));
      const l = model?.fragments[index]?.links.find((x) => x.label === d.label);
      const a = el('a', l && !l.resolved ? 'vdd-link vdd-broken' : 'vdd-link', l?.targetName ?? d.url);
      a.title = l ? `${linkTitle(l, d.url)}\n${d.url}` : d.url;
      a.addEventListener('click', () => l && follow(l));
      row.append(a);
      this.dom.append(row);
    }
  }

  stopEvent() {
    return true;
  }
}

class RawView implements NodeView {
  dom: HTMLElement;
  contentDOM: HTMLElement;

  constructor(node: PMNode, pmView: EditorView, getPos: () => number | undefined) {
    this.dom = el('div', `vdd-raw vdd-raw-${node.attrs.reason}`);
    const label = RAW_LABEL[node.attrs.reason] ?? RAW_LABEL.unsupported;
    const pos = getPos();
    const index = pos === undefined ? -1 : pmView.state.doc.resolve(pos).index(0);
    if (label[0]) {
      const head = el('div', 'vdd-raw-label', t(label[0], label[1]));
      head.contentEditable = 'false';
      // HTML tables (with merged cells) in Markdown (EDT-006).
      if (node.attrs.reason === 'html' && findHtmlTable(node.textContent)) {
        head.append(
          actionButton(t('Edit table…', 'Tabelle bearbeiten…'), async () => {
            const at = getPos();
            const current = at === undefined || !view ? null : view.state.doc.nodeAt(at);
            if (!current || at === undefined || !view) return;
            const edited = await editHtmlTable(current.textContent, { t, title: t('Table', 'Tabelle') });
            if (edited === null || edited === current.textContent || !view) return;
            view.dispatch(view.state.tr.replaceWith(at + 1, at + current.nodeSize - 1, schema.text(edited)));
          }),
        );
      }
      // Markdown tables open in the table editor (EDT-006).
      const table = node.attrs.reason === 'table' ? parseMarkdownTable(node.textContent) : null;
      if (table) {
        head.append(
          actionButton(t('Edit table…', 'Tabelle bearbeiten…'), async () => {
            const edited = await editTable(table, { t, title: t('Table', 'Tabelle'), shape: true, caption: false });
            const at = getPos();
            if (!edited || at === undefined || !view) return;
            const current = view.state.doc.nodeAt(at);
            if (!current) return;
            view.dispatch(view.state.tr.replaceWith(at + 1, at + current.nodeSize - 1, schema.text(serializeMarkdownTable(edited))));
          }),
        );
      }
      // … and become fragments of their own (STR-018).
      if (node.attrs.reason === 'table' && isObject(node.textContent)) {
        head.append(
          actionButton(t('Into its own fragment…', 'In eigenes Fragment…'), () => {
            const at = getPos();
            if (at === undefined || !view) return;
            const $at = view.state.doc.resolve(at);
            void promoteObject(ctx, $at.index(0), objectParts($at.index(0), $at.index(1)));
          }),
        );
      }
      this.dom.append(head);
    }
    if (node.attrs.reason === 'html' || node.attrs.reason === 'placeholder') {
      const preview = el('div', 'vdd-raw-preview');
      preview.contentEditable = 'false';
      preview.append(sanitize(node.textContent));
      // Expected content of DocDir placeholders (EDT-010).
      const f = model?.fragments[index];
      if (f) fillPlaceholders(preview, f);
      this.dom.append(preview);
    }
    const pre = el('pre', 'vdd-raw-source');
    this.contentDOM = document.createElement('code');
    pre.append(this.contentDOM);
    this.dom.append(pre);
  }

  ignoreMutation(m: MutationRecord | { type: 'selection'; target: Node }) {
    return !this.contentDOM.contains(m.target);
  }
}

// --------------------------------------------------------------- document

function fragmentNode(f: DocFragment, index: number): PMNode {
  const md = f.content.kind === 'markdown' && !f.generated && !f.imported;
  if (md) return schema.nodes.fragment.create({ index, md: true }, markdownToBlocks(f.source ?? '', originals));
  return schema.nodes.fragment.create({ index, md: false }, schema.nodes.foreign.create({ index }));
}

function buildDoc(m: DocumentModel): PMNode {
  originals = new Map();
  return schema.nodes.doc.create(null, m.fragments.map(fragmentNode));
}

/** Text edits must stay inside one editable fragment; structure changes
 *  (adding/removing fragments) go through explicit commands. */
function allowed(tr: Transaction, state: EditorState): boolean {
  if (!tr.docChanged || tr.getMeta('vdd-external')) return true;
  if (tr.doc.childCount !== state.doc.childCount) return false;
  for (let i = 0; i < tr.doc.childCount; i++) {
    const before = state.doc.child(i);
    if (before !== tr.doc.child(i) && !before.attrs.md) return false;
  }
  return true;
}

function trackChanges(before: PMNode, after: PMNode) {
  for (let i = 0; i < after.childCount; i++) {
    if (before.child(i) !== after.child(i)) dirty.add(i);
  }
  clearTimeout(saveTimer);
  saveTimer = setTimeout(flush, 500);
}

/** Sends the Markdown of all edited fragments to the host. */
function flush() {
  if (!view || !model) return;
  for (const i of dirty) {
    const f = model.fragments[i];
    const text = blocksToMarkdown(view.state.doc.child(i), originals);
    if (text !== f.source) {
      host.post({ type: 'save', dir: f.dir, file: f.contentFile ?? 'text.md', text });
      f.source = text;
    }
  }
  dirty.clear();
}

/** Whether fragment `index` is shown as one Markdown source block. */
function isSource(index: number): boolean {
  const node = view?.state.doc.child(index);
  return !!node && node.childCount === 1 && node.firstChild!.type.name === 'raw' && node.firstChild!.attrs.reason === 'source';
}

/** Switches between visual and source editing of a fragment (EDT-005). */
function toggleSource(index: number) {
  if (!view || !model) return;
  const node = view.state.doc.child(index);
  const f = model.fragments[index];
  if (!node.attrs.md) {
    host.post({ type: 'openFile', dir: f.dir, file: f.contentFile ?? 'name.txt' });
    return;
  }
  const content = isSource(index)
    ? markdownToBlocks(node.textContent + '\n', originals)
    : [schema.nodes.raw.create({ reason: 'source', after: '\n' }, schema.text(blocksToMarkdown(node, originals).replace(/\n$/, '') || ' '))];
  const pos = posOf(view.state.doc, index);
  view.dispatch(view.state.tr.replaceWith(pos + 1, pos + node.nodeSize - 1, content));
  labelAutorefs();
}

/** Model entry of a link written in the editor, until the model is refreshed. */
function newLink(f: DocFragment, raw: string, label: string, targetUrn: string, target: { name: string | null; label?: string | null; rel?: string | null; kind?: string | null }): DocLink {
  return {
    kind: 'text',
    file: f.contentFile ?? 'text.md',
    start: { line: 0, col_utf16: 0, byte: 0 },
    end: { line: 0, col_utf16: 0, byte: 0 },
    raw,
    label,
    rel: target.rel ?? null,
    targetUrn,
    resolved: true,
    targetName: target.name,
    targetLabel: target.label ?? null,
    targetKind: target.kind ?? null,
  } as DocLink;
}

/** Clipboard with formatting and link definitions (EDT-022). */
const clipboardPlugin = () =>
  clipboard({
    links: (index) => model?.fragments[index]?.links ?? [],
    added(index, label, url, info) {
      const f = model?.fragments[index];
      const urn = /urn:uuid:[0-9a-f-]+/i.exec(url)?.[0];
      if (f && urn) f.links.push(newLink(f, url, label, urn, { ...info, rel: /[?&]rel=([^&#]+)/.exec(url)?.[1] }));
    },
  });

/** Plugins of the editor; also used when the shortcuts change. */
function plugins(): Plugin[] {
  return [globalKeys(), history(), clipboardPlugin(), listTyping(() => inText()), textKeys(), keymap(baseKeymap)];
}

/** Inserts a DocDir link at the cursor: `[][Label]`, or `[text][Label]`
 *  around the selection, plus the reference definition (REF-003). */
async function insertLink() {
  if (!view || !model) return;
  const state = view.state;
  const index = cursorIndex();
  if (!state.doc.child(index).attrs.md || isSource(index)) return;
  const { from, to, empty } = state.selection;
  const picked = await pickTarget(t, empty ? '' : state.doc.textBetween(from, to));
  view.focus();
  if (!picked?.target.urn || !view) return;
  const f = model.fragments[index];

  // Label: alias of the target, unique among the fragment's definitions.
  let tr = view.state.tr;
  const defs: { label: string; url: string; space: string }[] = [];
  tr.doc.child(index).forEach((child) => {
    if (child.type.name === 'refdefs') defs.push(...child.attrs.defs);
  });
  const base = (picked.target.aliasPath.split('/').pop() ?? 'Ref').replace(/!$/, '') || 'Ref';
  const taken = new Set([...defs.map((d) => d.label.toLowerCase()), ...f.links.map((l) => (l.label ?? '').toLowerCase())]);
  let label = base;
  for (let n = 2; taken.has(label.toLowerCase()); n++) label = `${base}${n}`;
  const url = `dd:${picked.target.urn}${picked.rel ? `?rel=${picked.rel}` : ''}`;

  // Show the speaking name right away (the model is refreshed on save).
  f.links.push(newLink(f, url, label, picked.target.urn, { name: picked.target.name, rel: picked.rel, kind: picked.target.kind }));

  if (empty) tr = tr.replaceSelectionWith(schema.nodes.autoref.create({ ref: label }), false);
  else tr = tr.addMark(from, to, schema.marks.link.create({ form: 'full', ref: label }));
  const def = { label, url, space: ' ' };
  tr = addDefs(tr, index, [def]);
  view.dispatch(tr.scrollIntoView());
  labelAutorefs();
}

/** Markdown of fragment `index` before and from the block with the cursor (STR-007). */
function splitParts(index: number, block?: number): [string, string] | null {
  if (!view) return null;
  const node = view.state.doc.child(index);
  const $from = view.state.selection.$from;
  if (!node.attrs.md || isSource(index)) return null;
  if (block === undefined && ($from.index(0) !== index || $from.depth < 1)) return null;
  const at = block ?? $from.index(1);
  if (at <= 0 || at >= node.childCount) return null;
  const blocks: PMNode[] = [];
  node.forEach((b) => blocks.push(b));
  const first = node.copy(PMFragment.fromArray(blocks.slice(0, at)));
  const second = node.copy(PMFragment.fromArray(blocks.slice(at)));
  const a = blocksToMarkdown(first, originals).trim();
  const b = blocksToMarkdown(second, originals).trim();
  return a && b ? [a, b] : null;
}

function blockTexts(index: number): string[] {
  const node = view?.state.doc.child(index);
  const out: string[] = [];
  if (node?.attrs.md && !isSource(index)) node.forEach((b) => out.push(blocksToMarkdown(node.copy(PMFragment.from(b)), originals).trim()));
  return out;
}

/**
 * Table, image or diagram of fragment `index` with the Markdown around it
 * (STR-018): the block `block`, the one at the cursor or the only one.
 */
function objectParts(index: number, block?: number): Parts | null {
  const node = view?.state.doc.child(index);
  if (!view || !node?.attrs.md) return null;
  const $from = view.state.selection.$from;
  const here = $from.index(0) === index;
  const texts: string[] = [];
  let cursor = block ?? -1;
  if (isSource(index)) {
    // Blocks of the Markdown source; the cursor is an offset in it.
    let end = 0;
    for (const b of parse(node.textContent)) {
      const start = end;
      const text = serializeBody(b) + b.after;
      end += text.length;
      if (here && $from.depth > 1 && $from.parentOffset >= start && $from.parentOffset <= end) cursor = texts.length;
      texts.push(text);
    }
  } else {
    node.forEach((b) => texts.push(blocksToMarkdown(node.copy(PMFragment.from(b)), originals)));
    if (block === undefined && here) cursor = $from.index(1);
  }
  const at = objectAt(texts, cursor);
  if (at < 0) return null;
  const join = (from: number, to: number) => {
    if (isSource(index)) return texts.slice(from, to).join('');
    const blocks: PMNode[] = [];
    node.forEach((b, _, i) => i >= from && i < to && blocks.push(b));
    return blocks.length ? blocksToMarkdown(node.copy(PMFragment.fromArray(blocks)), originals) : '';
  };
  const trim = (s: string) => s.replace(/^(?:[ \t]*\n)+/, '').trimEnd();
  return { before: trim(join(0, at)), object: trim(texts[at]), after: trim(join(at + 1, texts.length)) };
}

/** Context for structure operations and further functions. */
const ctx: features.Ctx = {
  model: () => model!,
  t,
  flush: () => flush(),
  isSource,
  toggleSource,
  insertLink: () => void insertLink(),
  splitParts,
  blockTexts,
  objectParts,
  jump: (index) => jump(index),
  openFragment: (dir) => host.post({ type: 'openFragment', dir }),
  refreshMarkers: () => refreshMarkers(),
  showDocDir: (urn) => host.post({ type: 'showDocDir', urn }),
  rendered: renderedObject,
  openLink: (target) => host.post(/^urn:/i.test(target) ? { type: 'openUrn', urn: target } : { type: 'openOrigin', url: target }),
};

/** Index of the fragment containing the selection. */
function currentFragment(state: EditorState): number {
  return state.doc.resolve(state.selection.from).index(0);
}

/**
 * Table, image or diagram chosen with a click or from the outline. It holds
 * no text cursor, but counts as the fragment with the cursor (EDT-023) until
 * the cursor is used in the text again.
 */
let chosenObject: number | null = null;
/** Fragment marked as the one with the cursor. */
let marked = -1;

/** Index of the fragment with the cursor: commands and the info panel use it. */
function cursorIndex(): number {
  return chosenObject ?? (view ? currentFragment(view.state) : 0);
}

/** The info panel follows the cursor, never the scroll position (EDT-023). */
function followCursor() {
  if (!model || !view || !info) return;
  const index = cursorIndex();
  const f = model.fragments[index];
  if (!f) return;
  if (marked !== index) {
    document.querySelector('#editor .vdd-cursor')?.classList.remove('vdd-cursor');
    document.querySelector(`#editor [data-index="${index}"]`)?.classList.add('vdd-cursor');
    marked = index;
  }
  layout?.setCurrent(f.alias, f.name);
  info.show(f);
}

/** Puts the fragment with the cursor to `index`: text cursor at its start or the object itself. */
function setCursor(index: number, focus = true) {
  if (!view) return;
  chosenObject = null;
  if (view.state.doc.child(index).attrs.md) {
    try {
      const start = posOf(view.state.doc, index) + 1;
      view.dispatch(view.state.tr.setSelection(TextSelection.near(view.state.doc.resolve(start), 1)));
      if (focus) view.focus();
    } catch {
      // no text position: only scroll
    }
  } else chosenObject = index;
  followCursor();
  toolbar?.update();
}

/** Clicks on objects choose them; the text cursor ends the choice. */
function watchCursor(root: HTMLElement) {
  const at = (e: Event) => {
    const target = e.target instanceof Element ? e.target : null;
    if (!target?.closest('.vdd-content')) return; // margin: keeps the cursor (STR-007)
    const index = fragmentIndexOf(target);
    if (index < 0 || !view) return;
    chosenObject = view.state.doc.child(index).attrs.md ? null : index;
    followCursor();
    toolbar?.update();
  };
  root.addEventListener('mousedown', at, true);
  root.addEventListener('focusin', (e) => {
    // The editor itself gets the focus without a new cursor.
    if (e.target !== view?.dom) at(e);
  });
  root.addEventListener(
    'keydown',
    (e) => {
      if (chosenObject === null || e.target !== view?.dom || e.altKey) return;
      if (!/^(Arrow|Home$|End$|Page)/.test(e.key) && (e.ctrlKey || e.metaKey || !(e.key.length === 1 || ['Enter', 'Backspace', 'Delete', 'Tab'].includes(e.key)))) return;
      chosenObject = null;
      followCursor();
      toolbar?.update();
    },
    true,
  );
}

function structureKey(fn: (index: number) => void) {
  return (state: EditorState) => {
    fn(currentFragment(state));
    return true;
  };
}

/** Keymap of the text (EDT-019). */
function textKeys() {
  const link: Command = () => {
    void insertLink();
    return true;
  };
  return textKeymap({ 'link.insert': link, undo: undoAny() }, flush);
}

/**
 * Global actions (EDT-019) before every text keymap: ProseMirror's base
 * keymap binds some of their keys too (Mod-Enter, Alt-ArrowUp/Down) and
 * would otherwise swallow them.
 */
function globalKeys() {
  return new Plugin({
    props: {
      handleKeyDown(_view, e) {
        const id = keyTable.actionFor(e, ['global']);
        if (!id || !runAction(id)) return false;
        e.preventDefault();
        return true;
      },
    },
  });
}

/** Applies changed shortcuts: text keymap and toolbar labels. */
function applyKeybindings(map: Record<string, string> | null | undefined) {
  keyTable.setOverrides(map);
  if (view) view.updateState(view.state.reconfigure({ plugins: plugins() }));
  if (toolbar) {
    const fresh = new Toolbar(tools(), lang.startsWith('de'));
    toolbar.dom.replaceWith(fresh.dom);
    toolbar = fresh;
    toolbar.update();
  }
}

/** Runs an action of the shortcut table on the current fragment (or `index`). */
function runAction(id: string, index?: number): boolean {
  if (!model) return false;
  // The text is locked while the layout is arranged (EDT-024).
  if (layout?.editing && id !== 'layout.mode') return false;
  if (compare.isOpen()) {
    compare.compareAction(id);
    return true;
  }
  const i = index ?? cursorIndex();
  const f = model.fragments[i];
  if (!f) return false;
  const at = f.depth === 0 ? 'first-child' : 'after';
  switch (id) {
    case 'insert.textAfter':
      void structure.insertText(ctx, f, at);
      return true;
    case 'insert.sectionAfter':
      void structure.insertSection(ctx, f, at);
      return true;
    case 'insert.menu':
      menu(toolButton('insert'), features.insertMenuItems(ctx, i));
      return true;
    case 'move.up':
      void structure.move(ctx, i, -1);
      return true;
    case 'move.down':
      void structure.move(ctx, i, 1);
      return true;
    case 'move.indent':
      void structure.nest(ctx, i, true);
      return true;
    case 'move.outdent':
      void structure.nest(ctx, i, false);
      return true;
    case 'fragment.duplicate':
      if (f.depth > 0) void features.duplicate(ctx, f);
      return true;
    case 'fragment.menu':
      menu(toolButton('fragment'), features.fragmentMenuItems(ctx, i));
      return true;
    case 'fragment.promote':
      void promoteObject(ctx, i, objectParts(i));
      return true;
    case 'fragment.meta':
      void features.metaForm(ctx, f);
      return true;
    case 'fragment.annotate':
      void features.addComment(ctx, f);
      return true;
    case 'fragment.source':
      toggleSource(i);
      return true;
    case 'fragment.delete':
      if (f.depth > 0) void structure.remove(ctx, f);
      return true;
    case 'comment.next':
    case 'comment.prev':
      gotoComment(i, id === 'comment.next' ? 1 : -1);
      return true;
    case 'comments.menu':
      menu(toolButton('comments'), [
        { label: t('Next comment', 'Nächster Kommentar'), hint: features.key(ctx, 'comment.next'), run: () => gotoComment(i, 1) },
        { label: t('Previous comment', 'Vorheriger Kommentar'), hint: features.key(ctx, 'comment.prev'), run: () => gotoComment(i, -1) },
        { label: t('List in the navigation pane', 'Liste in der Navigationsleiste'), run: () => showCommentList() },
      ]);
      return true;
    case 'nav.toggle':
      toggleNav();
      return true;
    case 'info.toggle':
      layout?.toggleInfo();
      return true;
    case 'layout.mode':
      layout?.setMode(!layout.editing);
      return true;
    case 'search':
      openSearch();
      return true;
    case 'document.menu':
      documentMenu();
      return true;
    case 'trace.menu':
      trace.traceMenu(ctx, toolButton('trace'), f);
      return true;
    case 'preview':
      features.showPreview(ctx);
      return true;
    case 'compare':
      compare.openCompare(ctx);
      return true;
    case 'build.menu':
      menu(toolButton('build'), buildItems());
      return true;
    case 'docdir.view':
      host.post({ type: 'showDocDir', urn: f.urn });
      return true;
    case 'keys.help':
      showKeys();
      return true;
  }
  return false;
}

/** Jumps to the next/previous fragment with comments (EDT-018). */
function gotoComment(from: number, dir: 1 | -1) {
  if (!model) return;
  const i = nextComment(model, from, dir, (x) => features.hiddenByView(model!, x));
  if (i < 0) {
    toast(t('The document has no comments.', 'Das Dokument hat keine Kommentare.'));
    return;
  }
  jump(i);
  const f = model.fragments[i];
  const withComments = model.fragments.filter((x) => x.annotations.length).length;
  const pos = model.fragments.slice(0, i + 1).filter((x) => x.annotations.length).length;
  const first = f.annotations[0].text.trim().split('\n')[0];
  toast(`💬 ${pos}/${withComments} · ${f.name}: ${first}`);
}

function showCommentList() {
  layout?.reveal('outline');
  nav?.showComments();
}

function showKeys() {
  features.showKeys(ctx, () => host.post({ type: 'customizeKeys' }));
}

/** Document-wide actions (EDT-019: toolbar "Document"). */
function documentMenu() {
  if (!model) return;
  flush();
  menu(toolButton('document'), features.documentMenuItems(ctx, { views: viewItems(), build: buildItems(), layout: layoutItems(), showKeys }));
}

/** Areas beside the text (EDT-023, EDT-024) in the document menu. */
function layoutItems(): MenuItem[] {
  return [
    { label: t('Info panel', 'Info-Panel'), hint: `${layout?.infoEnabled ? '✓ ' : ''}${features.key(ctx, 'info.toggle') ?? ''}`, tip: t('meta, relations, comments', 'Meta, Relationen, Kommentare'), run: () => runAction('info.toggle') },
    { label: t('Customize layout…', 'Layout anpassen…'), hint: features.key(ctx, 'layout.mode'), run: () => runAction('layout.mode') },
  ];
}

// ------------------------------------------------- toolbar and navigation

let toolbar: Toolbar | null = null;
let nav: NavPane | null = null;
let info: InfoPanel | null = null;
let layout: LayoutManager | null = null;
/** Layout stored by the host. */
let storedLayout: unknown = null;

/** Runs a ProseMirror command from the toolbar and returns to the text. */
function pm(cmd: Command) {
  return () => {
    if (!view) return;
    cmd(view.state, view.dispatch);
    view.focus();
  };
}

/** Runs a structure operation for the fragment at the cursor. */
function onFragment(fn: (index: number, f: DocFragment) => void) {
  return () => {
    if (!view || !model) return;
    const i = cursorIndex();
    fn(i, model.fragments[i]);
  };
}

/** Whether the cursor is in visually editable text. */
function inText(): boolean {
  if (!view || !model) return false;
  const i = cursorIndex();
  return !!view.state.doc.child(i)?.attrs.md && !isSource(i);
}

function markActive(type: MarkType): boolean {
  if (!view) return false;
  const { from, $from, to, empty } = view.state.selection;
  if (empty) return !!type.isInSet(view.state.storedMarks ?? $from.marks());
  return view.state.doc.rangeHasMark(from, to, type);
}

/**
 * Executed plans the host can undo, oldest first, each with the number of
 * text changes made before it: undo takes back text and plans in the reverse
 * order of the input (EDT-013).
 */
let plans: { textBefore: number }[] = [];

rpc.watchPlans({
  executing() {
    const p = { textBefore: 0 };
    if (view) {
      // Text typed from now on is a change of its own.
      view.dispatch(closeHistory(view.state.tr));
      p.textBefore = undoDepth(view.state);
    }
    plans.push(p);
    return () => (plans = plans.filter((x) => x !== p));
  },
  undoing: () => void plans.pop(),
});

function undoAny(): Command {
  return (state, dispatch) => {
    const last = plans[plans.length - 1];
    if ((!last || undoDepth(state) > last.textBefore) && undo(state, dispatch)) return true;
    void structure.undoStructure(ctx);
    return true;
  };
}

function tools(): ToolList {
  const k = (id: string) => keyTable.keyOf(id) || undefined;
  const mark = (id: string, icon: string, label: string, type: MarkType) => ({
    id,
    icon,
    label,
    key: k(`mark.${id}`),
    run: pm(toggleMark(type)),
    active: () => markActive(type),
    enabled: inText,
  });
  return [
    { id: 'nav', icon: '☰', label: t('Navigation pane', 'Navigationsleiste'), key: k('nav.toggle'), run: () => toggleNav(), active: () => !!layout?.visible('outline') },
    { id: 'search', icon: '⌕', label: t('Search all documents', 'In allen Dokumenten suchen'), key: k('search'), run: () => openSearch() },
    null,
    { id: 'undo', icon: '↶', label: t('Undo the last change', 'Letzte Änderung rückgängig'), key: k('undo'), run: pm(undoAny()) },
    { id: 'redo', icon: '↷', label: t('Redo text', 'Text wiederholen'), key: k('redo'), run: pm(redo) },
    null,
    mark('bold', 'B', t('Bold', 'Fett'), schema.marks.strong),
    mark('italic', 'I', t('Italic', 'Kursiv'), schema.marks.em),
    mark('code', '‹›', t('Code', 'Code'), schema.marks.code),
    mark('strike', 'S', t('Strikethrough', 'Durchgestrichen'), schema.marks.strike),
    { id: 'link', icon: '🔗', label: t('Insert link…', 'Link einfügen…'), key: k('link.insert'), run: () => void insertLink(), enabled: inText },
    {
      id: 'bullets',
      icon: '•≡',
      label: t('Bulleted list (or type "- ")', 'Aufzählung (oder „- “ tippen)'),
      key: k('list.bullet'),
      run: pm(toggleList(schema.nodes.bullet_list)),
      active: () => !!view && inList(view.state, schema.nodes.bullet_list),
      enabled: inText,
    },
    {
      id: 'numbers',
      icon: '1.≡',
      label: t('Numbered list (or type "1. ")', 'Nummerierung (oder „1. “ tippen)'),
      key: k('list.ordered'),
      run: pm(toggleList(schema.nodes.ordered_list)),
      active: () => !!view && inList(view.state, schema.nodes.ordered_list),
      enabled: inText,
    },
    null,
    { id: 'insert', icon: '+ ▾', label: t('Insert: fragment, image, diagram, table, placeholder, annotation', 'Einfügen: Fragment, Bild, Diagramm, Tabelle, Platzhalter, Annotation'), key: k('insert.menu'), run: () => runAction('insert.menu') },
    { id: 'comments', icon: '💬 ▾', label: t('Comments: next, previous, list', 'Kommentare: nächster, vorheriger, Liste'), key: k('comments.menu'), run: () => runAction('comments.menu') },
    { id: 'fragment', icon: '⋯ ▾', label: t('Fragment: arrange, convert, meta, annotations, delete', 'Fragment: anordnen, umwandeln, Meta, Annotationen, löschen'), key: k('fragment.menu'), run: () => runAction('fragment.menu') },
    null,
    {
      id: 'document',
      icon: t('Document ▾', 'Dokument ▾'),
      label: t('Document: meta, views, list view, names, template, build', 'Dokument: Meta, Views, Listenansicht, Namen, Vorlage, Build'),
      key: k('document.menu'),
      run: () => documentMenu(),
      active: () => !!features.view(),
    },
    { id: 'trace', icon: '⇄ ▾', label: t('Traceability: relation graph, impact, matrix, coverage', 'Traceability: Relationsgraph, Auswirkungen, Matrix, Abdeckung'), key: k('trace.menu'), run: () => runAction('trace.menu') },
    { id: 'build', icon: '▶ Build', label: t('DocDir build (HTML, PDF, …)', 'DocDir-Build (HTML, PDF, …)'), key: k('build.menu'), run: () => runAction('build.menu') },
  ];
}

function toolButton(id: string): HTMLElement {
  return document.querySelector<HTMLElement>(`[data-tool="${id}"]`) ?? document.body;
}

/** Starts a DocDir build; the host runs it (PRV-002). */
function buildStage(s: string): void {
  const go = () => {
    flush();
    host.post({ type: 'build', stage: s });
  };
  // Pre-check (STR-017): a copied-in document must be in the flake.nix first.
  if (!model?.unregistered) go();
  else void features.ensureRegistered(ctx).then((ok) => ok && go());
}

/** Output of the DocDir build (PRV-002); the host runs it. */
function buildItems(): MenuItem[] {
  const stage = (s: string) => () => buildStage(s);
  return [
    { label: 'HTML', hint: 'html', run: stage('html') },
    { label: t('HTML (single file)', 'HTML (eine Datei)'), hint: 'html-one', run: stage('html-one') },
    { label: 'PDF', hint: 'pdf', run: stage('pdf') },
    { label: t('Full XML with revisions', 'Volltext-XML mit Revisionen'), hint: 'full', run: stage('full') },
    { label: t('Element list (CSV/XLSX)', 'Elementliste (CSV/XLSX)'), hint: 'list', run: stage('list') },
    { label: t('Build annotations (CSV/XLSX)', 'Build-Annotationen (CSV/XLSX)'), hint: 'log-annotations', run: stage('log-annotations') },
  ];
}

/** Chooses the view the document is filtered by (EDT-014). */
/** View filter entries (EDT-014) for the document menu; empty without views. */
function viewItems(): MenuItem[] {
  if (!model) return [];
  const views = features.allViews(model);
  if (!views.length) return [];
  const choose = (v: string | null) => {
    features.setView(v);
    refreshMarkers();
    toolbar?.update();
  };
  return [
    { label: t('All (no filter)', 'Alle (kein Filter)'), hint: features.view() ? '' : '✓', run: () => choose(null) },
    ...views.map((v) => ({ label: v, hint: features.view() === v ? '✓' : '', run: () => choose(v) })),
  ];
}

/** Creates toolbar and navigation pane once (they survive re-renders). */
function setupChrome() {
  if (toolbar) return;
  toolbar = new Toolbar(tools(), lang.startsWith('de'));
  nav = new NavPane({
    t,
    model: () => model,
    jump: (index) => {
      layout?.closeStrip();
      jump(index);
    },
    openElsewhere: (r) => host.post({ type: 'openFragment', dir: r.dir }),
    hidden: (i) => !!model && features.hiddenByView(model, i),
    git: (dir) => features.gitOf(dir),
    move: (i, anchor, placement, copy) => {
      if (!model) return;
      const method = copy ? 'vdd/planCopy' : 'vdd/planMove';
      void structure.run(ctx, rpc.call<structure.Plan>(method, { dir: model.fragments[i].dir, anchor: model.fragments[anchor].dir, placement }));
    },
    keyAction: (i, e) => {
      const id = keyTable.actionFor(e, ['outline', 'global']);
      return !!id && runAction(id, i);
    },
  });
  document.body.prepend(toolbar.dom);
  document.body.classList.add('vdd-app');
  setupAreas(nav);
  watchCursor(document.getElementById('editor')!);

  // Shortcuts of the action table that work everywhere in the editor window
  // (EDT-019); text shortcuts are handled by the editor's keymap first.
  document.addEventListener('keydown', (e) => {
    if (e.defaultPrevented || (e.target as Element | null)?.closest?.('.vdd-overlay, .vdd-menu, input, textarea, select')) return;
    const id = keyTable.actionFor(e, ['global']);
    if (id && runAction(id)) e.preventDefault();
  });
  // The outline follows the scroll position.
  let pending = false;
  window.addEventListener('scroll', () => {
    hideLinkTip();
    if (pending) return;
    pending = true;
    requestAnimationFrame(() => {
      pending = false;
      nav?.setCurrent(topFragment());
    });
  });
}

/** Outline, meta, relations and comments as areas around the text (EDT-023, EDT-024). */
function setupAreas(nav: NavPane) {
  info = new InfoPanel({
    ctx,
    follow: (l) => {
      const i = model?.fragments.findIndex((f) => f.urn === l.targetUrn) ?? -1;
      if (i >= 0) jump(i);
      else host.post({ type: 'openUrn', urn: l.targetUrn });
    },
    openSource: (l) => {
      const i = l.sameArticle && l.fromUrn ? (model?.fragments.findIndex((f) => f.urn === l.fromUrn) ?? -1) : -1;
      if (i >= 0) jump(i);
      else host.post({ type: 'openFile', dir: l.fromDir, file: l.file, line: l.line });
    },
    count: (area, n, level) => layout?.setCount(area, n, level),
    metaVisible: () => !!layout?.visible('meta'),
  });
  layout = new LayoutManager(
    [
      { id: 'outline', title: t('Navigation', 'Navigation'), dom: nav.dom },
      { id: 'meta', title: 'Meta', dom: info.meta, info: true },
      { id: 'relations', title: t('Relations', 'Relationen'), dom: info.relations, info: true },
      { id: 'comments', title: t('Comments', 'Kommentare'), dom: info.comments, info: true },
    ],
    storedLayout,
    {
      t,
      save: (l) => host.post({ type: 'layout', layout: l }),
      mode: (on) => {
        if (on) flush();
        for (const id of ['header', 'editor']) document.getElementById(id)!.inert = on;
        if (!on) view?.focus();
      },
      changed: () => layoutChanged(),
      showCurrent: () => {
        layout?.closeStrip();
        scrollToFragment(cursorIndex(), 'center');
      },
    },
  );
  toolbar!.dom.before(layout.bar);
  layoutChanged();
  // Shortcuts in the areas: undo works on the document unless a field holds
  // text that is not saved; showing and arranging areas also from a field.
  for (const dom of [info.meta, info.relations, info.comments]) {
    dom.addEventListener('keydown', (e) => {
      const target = e.target as Element;
      if (keyTable.matches(e, keyTable.keyOf('undo')) && !hasUnsavedText(target)) {
        e.preventDefault();
        if (view) undoAny()(view.state, view.dispatch);
        return;
      }
      const id = target.matches('input, textarea, select') ? keyTable.actionFor(e, ['global']) : null;
      if (id && ['info.toggle', 'layout.mode', 'nav.toggle', 'search', 'comment.next', 'comment.prev'].includes(id) && runAction(id)) e.preventDefault();
    });
  }
}

/** Areas moved: the text keeps clear of them. */
function layoutChanged() {
  if (!layout) return; // still under construction
  document.body.classList.toggle('vdd-nav-open', layout.visible('outline'));
  const bottom = layout.bottom;
  view?.setProps({ scrollThreshold: { top: 0, right: 0, left: 0, bottom }, scrollMargin: { top: 5, right: 5, left: 5, bottom: bottom + 5 } });
  info?.shown();
  toolbar?.update();
}

function toggleNav() {
  layout?.toggle('outline');
}

function openSearch() {
  layout?.reveal('outline');
  nav?.focusSearch();
}

function scrollToFragment(index: number, block: ScrollLogicalPosition) {
  const e = document.querySelector(`#editor [data-index="${index}"]`);
  e?.scrollIntoView({ behavior: 'smooth', block });
  e?.classList.add('vdd-flash');
  setTimeout(() => e?.classList.remove('vdd-flash'), 1200);
}

/** Index of the first fragment visible below the toolbar. */
function topFragment(): number {
  const top = (toolbar?.dom.getBoundingClientRect().bottom ?? 0) + 8;
  const els = document.querySelectorAll<HTMLElement>('#editor [data-index]');
  let found = 0;
  for (const e of Array.from(els)) {
    if (e.getBoundingClientRect().top > top) break;
    found = Number(e.getAttribute('data-index'));
  }
  return found;
}

/** Scrolls to fragment `index` and puts the cursor at its start. */
function jump(index: number) {
  if (!view || !model) return;
  if (index < 0 || index >= view.state.doc.childCount) return;
  setCursor(index);
  scrollToFragment(index, 'start');
  nav?.setCurrent(index);
}

function render(m: DocumentModel) {
  // The cursor stays in its fragment, also when fragments were added or removed.
  const last = model && view ? model.fragments[cursorIndex()]?.dir : undefined;
  model = m;
  setObjectTypes(m.objectTypes);
  document.title = m.name;
  setupChrome();
  const root = document.getElementById('editor')!;
  const header = document.getElementById('header')!;
  header.textContent = '';
  header.append(el('h1', 'vdd-title', m.name), el('div', 'vdd-subtitle', m.alias));
  const state = EditorState.create({
    doc: buildDoc(m),
    plugins: plugins(),
  });
  view?.destroy();
  chosenObject = null;
  marked = -1;
  // The history of the text starts again.
  plans.forEach((p) => (p.textBefore = 0));
  view = new EditorView(root, {
    state,
    nodeViews: {
      fragment: (n) => new FragmentView(n),
      foreign: (n) => new ForeignView(n),
      refdefs: (n, v, p) => new RefDefsView(n, v, p),
      raw: (n, v, p) => new RawView(n, v, p),
    },
    dispatchTransaction(tr) {
      if (!view) return;
      if (!allowed(tr, view.state)) return;
      const before = view.state.doc;
      if (tr.docChanged && !tr.getMeta('vdd-external')) chosenObject = null;
      view.updateState(view.state.apply(tr));
      if (tr.docChanged && !tr.getMeta('vdd-external')) trackChanges(before, view.state.doc);
      if (tr.docChanged && ['paste', 'drop'].includes(tr.getMeta('uiEvent'))) labelAutorefs();
      toolbar?.update();
      if (tr.selectionSet) nav?.setCurrent(currentFragment(view.state));
      if (tr.selectionSet || tr.docChanged) followCursor();
    },
    handlePaste(v, e) {
      // Pasted images become image/figure fragments (STR-004).
      const file = Array.from(e.clipboardData?.files ?? []).find((f) => f.type.startsWith('image/'));
      if (!file) return false;
      const index = currentFragment(v.state);
      const reader = new FileReader();
      reader.onload = () => {
        const data = String(reader.result).split(',')[1] ?? '';
        const ext = file.type.split('/')[1].replace('svg+xml', 'svg');
        const f = model!.fragments[index];
        void structure.insertImage(ctx, f, f.depth === 0 ? 'first-child' : 'after', { ext, data });
      };
      reader.readAsDataURL(file);
      return true;
    },
    handleDOMEvents: {
      mouseover(_, e) {
        const target = (e.target as Element).closest?.('.vdd-link, .vdd-autoref');
        if (!target || target.closest('.vdd-refdefs')) return false;
        const index = fragmentIndexOf(target);
        const l = findLink(index, target.getAttribute('data-ref') || null, target.getAttribute('data-href') || null);
        // A floating tip outside the editor: changing attributes inside the
        // editable DOM makes ProseMirror re-read it, which dropped the link mark.
        showLinkTip(target as HTMLElement, linkTitle(l, target.getAttribute('data-ref') ?? '') + '\n' + t('Ctrl+click to follow', 'Strg+Klick zum Folgen'));
        return false;
      },
      mouseout(_, e) {
        if ((e.target as Element).closest?.('.vdd-link, .vdd-autoref')) hideLinkTip();
        return false;
      },
      click(_, e) {
        const me = e as MouseEvent;
        const target = (me.target as Element).closest?.('.vdd-link, .vdd-autoref');
        if (!target || !(me.ctrlKey || me.metaKey)) return false;
        const l = findLink(fragmentIndexOf(target), target.getAttribute('data-ref') || null, target.getAttribute('data-href') || null);
        const href = target.getAttribute('data-href') ?? '';
        if (l) follow(l);
        // Web links open in the browser (the host refuses them offline).
        else if (/^https?:/i.test(href)) host.post({ type: 'openOrigin', url: href });
        return true;
      },
    },
  });
  // For automated tests and host integrations.
  (window as unknown as { vddView: EditorView }).vddView = view;
  labelAutorefs();
  nav?.render();
  const at = last === undefined ? -1 : m.fragments.findIndex((f) => f.dir === last);
  if (at > 0) setCursor(at, false);
  followCursor();
  layoutChanged();
}

let linkTip: HTMLElement | null = null;

/** Tooltip of a link, placed below it; lives outside the editor DOM. */
function showLinkTip(target: HTMLElement, text: string) {
  linkTip ??= el('div', 'vdd-link-tip');
  linkTip.textContent = text;
  const r = target.getBoundingClientRect();
  linkTip.style.left = `${Math.max(4, r.left)}px`;
  linkTip.style.top = `${r.bottom + 4}px`;
  if (!linkTip.isConnected) document.body.append(linkTip);
}

function hideLinkTip() {
  linkTip?.remove();
}

/** Shows the DocDir label or speaking name on `[][ref]` links (REF-001). */
function labelAutorefs() {
  document.querySelectorAll<HTMLElement>('.vdd-autoref').forEach((e) => {
    const l = findLink(fragmentIndexOf(e), e.getAttribute('data-ref'), null);
    e.textContent = l?.targetLabel ?? l?.targetName ?? e.getAttribute('data-ref') ?? '';
    if (l && !l.resolved) e.classList.add('vdd-broken');
  });
}

/** Applies a new model after changes on disk, keeping edited fragments. */
/** Scrolls to the fragment in `dir` and places the cursor at its end. */
function focusFragment(dir: string) {
  if (!view || !model) return;
  const index = model.fragments.findIndex((f) => f.dir === dir);
  if (index < 0) return;
  chosenObject = null;
  const node = view.state.doc.child(index);
  const end = posOf(view.state.doc, index) + node.nodeSize - 1;
  if (node.attrs.md) {
    try {
      view.dispatch(view.state.tr.setSelection(TextSelection.near(view.state.doc.resolve(end - 1), -1)));
      view.focus();
    } catch {
      // selection outside text: only scroll
    }
  } else chosenObject = index;
  followCursor();
  scrollToFragment(index, 'center');
}

function update(m: DocumentModel) {
  if (!view || !model || m.fragments.length !== model.fragments.length || m.fragments.some((f, i) => f.dir !== model!.fragments[i].dir)) {
    flush();
    render(m);
    return;
  }
  let tr = view.state.tr.setMeta('vdd-external', true).setMeta('addToHistory', false);
  m.fragments.forEach((f, i) => {
    const old = model!.fragments[i];
    if (f.source === old.source || dirty.has(i)) return;
    const pos = posOf(tr.doc, i);
    tr = tr.replaceWith(pos, pos + tr.doc.child(i).nodeSize, fragmentNode(f, i));
  });
  // Counters, name and annotations of a fragment may have changed (EDT-023).
  const frame = (f: DocFragment) => JSON.stringify({ ...f, source: null, objectSource: null });
  const redraw = m.fragments.map((f, i) => i).filter((i) => frame(m.fragments[i]) !== frame(model!.fragments[i]));
  model = m;
  setObjectTypes(m.objectTypes);
  view.dispatch(tr);
  for (const i of redraw) {
    const dom = document.querySelector<HTMLElement>(`#editor section[data-index="${i}"]`);
    if (dom) fillFrame(dom, i);
  }
  labelAutorefs();
  // Hints at the elements belong to the new model; renders the navigation, too.
  refreshMarkers();
  followCursor();
}

function posOf(doc: PMNode, index: number): number {
  let pos = 0;
  for (let i = 0; i < index; i++) pos += doc.child(i).nodeSize;
  return pos;
}

/** Offline mode (ENV-006): the address to copy instead of an opened browser. */
function showOfflineLink(url: string) {
  modal((close) => {
    const address = h('input', { type: 'text', readonly: 'readonly', value: url, class: 'vdd-offline-link' }) as HTMLInputElement;
    const copy = h('button', { class: 'vdd-primary' }, t('Copy address', 'Adresse kopieren'));
    copy.addEventListener('click', () => {
      address.select();
      document.execCommand('copy');
      close();
      toast(t('Address copied.', 'Adresse kopiert.'));
    });
    const done = h('button', {}, t('Close', 'Schließen'));
    done.addEventListener('click', close);
    return h(
      'div',
      {},
      h('h2', {}, t('Offline mode', 'Offline-Modus')),
      h('p', {}, t('Web links are not opened in the offline mode. The address:', 'Im Offline-Modus werden keine Weblinks geöffnet. Die Adresse:')),
      address,
      h('div', { class: 'vdd-buttons' }, done, copy),
    );
  });
}

host.onMessage((msg) => {
  switch (msg.type) {
    case 'load':
      trace.resetFacets();
      keyTable.setOverrides(msg.keybindings);
      lang = msg.lang;
      storedLayout = msg.layout;
      compare.setDisplay(msg.compare);
      document.documentElement.lang = lang.startsWith('de') ? 'de' : 'en';
      render(msg.model);
      features.refreshPreview();
      break;
    case 'keybindings':
      applyKeybindings(msg.map);
      break;
    case 'update':
      update(msg.model);
      features.refreshPreview();
      if (msg.focus) focusFragment(msg.focus);
      break;
    case 'focus': {
      const i = model?.fragments.findIndex((f) => f.dir === msg.dir) ?? -1;
      if (i >= 0) jump(i);
      break;
    }
    case 'response':
      rpc.resolve(msg.id, msg.result, msg.error);
      break;
    case 'buildState': {
      const b = toolButton('build');
      b.classList.toggle('vdd-building', msg.state === 'running');
      b.textContent = msg.state === 'running' ? '⏳ Build' : '▶ Build';
      if (msg.state === 'running') toast(t(`DocDir build started: ${msg.what}`, `DocDir-Build gestartet: ${msg.what}`));
      else if (msg.state === 'finished') toast(t(`DocDir build finished: ${msg.what}`, `DocDir-Build fertig: ${msg.what}`));
      else if (msg.state === 'failed') toast(t(`DocDir build failed: ${msg.what} – see log`, `DocDir-Build fehlgeschlagen: ${msg.what} – siehe Protokoll`), true);
      break;
    }
    case 'buildOutput':
      rendered = { available: msg.available, time: msg.time, objects: msg.objects };
      editedSinceBuild.clear();
      (msg.outdated ?? []).forEach((urn) => editedSinceBuild.add(urn));
      refreshDiagramPreviews();
      features.refreshPreview();
      break;
    case 'buildMessages':
      buildMessages = msg.messages;
      refreshMarkers();
      break;
    case 'gitStatus':
      features.setGitStatus(msg.status);
      refreshMarkers();
      break;
    case 'flush':
      flush();
      break;
    case 'offlineLink':
      showOfflineLink(msg.url);
      break;
  }
});
window.addEventListener('blur', flush);
rpc.init(host);
host.post({ type: 'ready' });
