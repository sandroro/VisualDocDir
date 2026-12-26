// Comparison of the documentation between two Git states (COL-004): changed
// elements at the left, their contents at the right – in one text with
// marked insertions and deletions, or old and new side by side. If the newer
// state is the working tree, it can be edited here. The language server
// computes the comparison (`vdd/docDiff`, vdd-core `doc_diff.rs`). It is a
// snapshot: only the user's own actions here compare again.
//
// dd:urn:uuid:6e55f345-6317-4223-acd1-3498618469a7?rel=implement

import { h, modal, toast } from './dialog';
import { hasChanges, lineRows, mergeDom, Part, sideOf } from './difflib';
import { filesPlan, join } from './features';
import type { Ctx } from './features';
import * as keys from './keys';
import { isPicture } from './objects';
import { renderBody } from './preview';
import * as rpc from './rpc';
import { Caret, caretAt, markdownEditor, sourceEditor, TextEditor } from './textedit';
import type { DocFragment, DocLink } from './types';

// ------------------------------------------------- data (vdd-core doc_diff.rs)

export type Point = 'worktree' | { rev: string } | { day: string };

interface StateInfo {
  spec: string;
  worktree: boolean;
  commit: string | null;
  short: string | null;
  date: string | null;
  subject: string | null;
}

type Change = 'new' | 'deleted' | 'moved' | 'renamed' | 'text' | 'object' | 'meta' | 'relations' | 'comments' | 'files';

interface Body {
  file: string;
  text: string | null;
}

interface Place {
  path: string;
  aliasPath: string;
  name: string;
  parent: string | null;
  dir: string | null;
}

interface Relative {
  op: string;
  urn: string;
  name: string | null;
}

interface Element {
  urn: string | null;
  id: string | null;
  name: string;
  changes: Change[];
  old: Place | null;
  new: Place | null;
  oldBody: Body | null;
  newBody: Body | null;
  meta: { key: string; old: string | null; new: string | null }[];
  relations: { added: boolean; rel: string; urn: string; name: string | null; rev: string | null }[];
  comments: { name: string; old: string | null; new: string | null }[];
  files: string[];
  predecessors: Relative[];
  successors: Relative[];
}

interface DocDiff {
  from: StateInfo;
  to: StateInfo;
  diverged: boolean;
  counts: Partial<Record<Change, number>>;
  documents: { alias: string; name: string; elements: Element[] }[];
  notCompared: { imported: string[]; generated: string[] };
}

interface Ref {
  name: string;
  date: string;
  subject: string;
}

const CHANGES: [Change, string, string][] = [
  ['new', 'New', 'Neu'],
  ['deleted', 'Deleted', 'Gelöscht'],
  ['moved', 'Moved', 'Verschoben'],
  ['renamed', 'Renamed', 'Umbenannt'],
  ['text', 'Text', 'Text'],
  ['object', 'Picture or diagram', 'Bild oder Diagramm'],
  ['meta', 'Meta', 'Meta'],
  ['relations', 'Relations', 'Relationen'],
  ['comments', 'Comments', 'Kommentare'],
  ['files', 'Files', 'Dateien'],
];

// -------------------------------------------------------------- user settings

interface Display {
  split: boolean;
  source: boolean;
}

/** Kept by the host per user. */
let display: Display = { split: false, source: false };
/** Chosen last, for as long as the editor is open. */
let last: { from: Point; to: Point } = { from: { rev: 'HEAD' }, to: 'worktree' };

export function setDisplay(stored: unknown): void {
  const s = stored as Partial<Display> | null | undefined;
  display = { split: s?.split === true, source: s?.source === true };
}

/** Style of the saved report: readable on its own, light, for printing too. */
const REPORT_CSS = `
body { font-family: arial, sans-serif; font-size: 15px; line-height: 1.45; max-width: 75rem; margin: 2rem auto; padding: 0 1rem; color: #1f2328; }
h1 { font-size: 1.5rem; } h2 { font-size: 1.2rem; }
section { border: 1px solid #d0d7de; border-radius: 6px; margin: 1rem 0; padding-bottom: 0.4rem; }
section > :not(header) { margin-left: 0.8rem; margin-right: 0.8rem; }
header { background: #f6f8fa; padding: 0.35rem 0.8rem; border-radius: 6px 6px 0 0; }
.vdd-compare-sign { margin-right: 0.5rem; font-weight: bold; }
.vdd-hint { color: #6e7781; font-size: 0.85em; margin-left: 0.4rem; }
.vdd-del, .vdd-diff-del { background: #ffebe9; } .vdd-ins, .vdd-diff-add { background: #e6ffec; }
.vdd-compare-text :not(del).vdd-del { box-shadow: -3px 0 0 #c0392b; text-decoration: line-through; }
.vdd-compare-text :not(ins).vdd-ins { box-shadow: -3px 0 0 #2e7d32; }
.vdd-compare-text h1 { font-size: 1.35em; }
.vdd-compare-columns { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 1rem; }
.vdd-compare-text table { border-collapse: collapse; } .vdd-compare-text th, .vdd-compare-text td { border: 1px solid #d0d7de; padding: 0.2rem 0.5rem; }
.vdd-compare-lines { width: 100%; table-layout: fixed; border-collapse: collapse; font-family: monospace; font-size: 0.85rem; }
.vdd-compare-lines td { white-space: pre-wrap; overflow-wrap: anywhere; vertical-align: top; padding: 0 0.4rem; } .vdd-compare-no { width: 2.2rem; color: #6e7781; }
.vdd-compare-meta th { text-align: left; font-weight: normal; color: #6e7781; padding-right: 1rem; }
img { max-width: 100%; } pre { white-space: pre-wrap; }
@media print { section { break-inside: avoid-page; } * { print-color-adjust: exact; } }`;

/** Below this width there is no room for two texts. */
const MIN_SPLIT = 900;

/** `2026-12-01…` as the user writes it. */
function dayText(iso: string, de: boolean): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  return m && de ? `${m[3]}.${m[2]}.${m[1]}` : iso.slice(0, 10);
}

const DAY = /^(\d{4}-\d{1,2}-\d{1,2}|\d{1,2}\.\d{1,2}\.\d{4})$/;

// ----------------------------------------------------------------------- view

export interface CompareOptions {
  from?: Point;
  to?: Point;
  /** Only this element with its subelements. */
  element?: DocFragment;
}

let current: Comparison | null = null;

export function openCompare(ctx: Ctx, o: CompareOptions = {}): void {
  ctx.flush();
  current?.close();
  current = new Comparison(ctx, o);
}

export function isOpen(): boolean {
  return !!current;
}

/** Runs an action of the shortcut table; the document behind gets none. */
export function compareAction(id: string): void {
  current?.action(id);
}

class Comparison {
  private readonly overlay: HTMLElement;
  private readonly bar = h('div', { class: 'vdd-compare-bar' });
  private readonly info = h('div', { class: 'vdd-compare-info' });
  private readonly chips = h('div', { class: 'vdd-compare-chips' });
  private readonly list = h('nav', { class: 'vdd-compare-list' });
  private readonly main = h('main', { class: 'vdd-compare-main', tabindex: '-1' });
  private from: Point;
  private to: Point;
  private scope: 'document' | 'element' | 'all';
  private mergeBase = false;
  private readonly hidden = new Set<Change>();
  private diff: DocDiff | null = null;
  private error = '';
  /** Whether the server compares; `again`: other states were chosen meanwhile. */
  private busy = false;
  private again = false;
  private closed = false;
  /** Pictures of commits. */
  private readonly objects = new Map<string, Promise<{ mime: string; data: string }>>();
  /** Pictures being loaded. */
  private pictures: Promise<unknown>[] = [];
  private cards: { e: Element; card: HTMLElement; entry: HTMLElement }[] = [];
  private at = -1;
  private editing: { e: Element; editor: TextEditor; base: string } | null = null;
  /** When the shown comparison was made. */
  private made = '';
  /** Changes made here that can be undone. */
  private undoable = 0;
  private refs: { tags: Ref[]; branches: Ref[]; commits: Ref[] } | null = null;
  private wasSplit = false;
  private readonly onResize = () => {
    if (this.split !== this.wasSplit && !this.editing) this.draw();
  };

  constructor(
    private readonly ctx: Ctx,
    private readonly o: CompareOptions,
  ) {
    this.from = o.from ?? last.from;
    this.to = o.to ?? last.to;
    this.scope = o.element && o.element.depth > 0 ? 'element' : 'document';
    const { t } = ctx;
    this.list.setAttribute('aria-label', t('Changed elements', 'Geänderte Elemente'));
    this.overlay = h('div', { class: 'vdd-compare', role: 'dialog', 'aria-label': t('Compare changes', 'Änderungen vergleichen'), tabindex: '-1' }, this.bar, this.info, this.chips, h('div', { class: 'vdd-compare-body' }, this.list, this.main));
    this.overlay.addEventListener('keydown', (e) => this.onKey(e));
    // Ctrl+Enter saves, before the text keymap uses it.
    this.overlay.addEventListener(
      'keydown',
      (e) => {
        if (!this.editing || e.key !== 'Enter' || !(e.ctrlKey || e.metaKey)) return;
        e.preventDefault();
        e.stopPropagation();
        void this.save();
      },
      true,
    );
    this.main.addEventListener('scroll', () => this.follow());
    document.documentElement.classList.add('vdd-preview-open');
    document.body.append(this.overlay);
    window.addEventListener('resize', this.onResize);
    this.overlay.focus();
    void this.load();
  }

  private get t() {
    return this.ctx.t;
  }

  private get de(): boolean {
    return this.t('en', 'de') === 'de';
  }

  private get narrow(): boolean {
    return window.innerWidth < MIN_SPLIT;
  }

  private get split(): boolean {
    return display.split && !this.narrow;
  }

  close(): void {
    this.editing?.editor.destroy();
    this.editing = null;
    window.removeEventListener('resize', this.onResize);
    document.documentElement.classList.remove('vdd-preview-open');
    this.overlay.remove();
    this.closed = true;
    if (current === this) current = null;
  }

  /** Closes after an edit in progress was saved. */
  private async leave(then?: () => void): Promise<void> {
    if (!(await this.save())) return;
    this.close();
    then?.();
  }

  // ------------------------------------------------------------------- data

  private async load(): Promise<void> {
    // One at a time: a comparison starts several Git processes.
    this.again = this.busy;
    if (this.busy) {
      this.drawBar();
      return;
    }
    this.busy = true;
    this.main.setAttribute('aria-busy', 'true');
    this.drawBar();
    if (!this.diff) this.main.replaceChildren(h('p', { class: 'vdd-hint' }, this.t('Comparing…', 'Vergleiche…')));
    const range = { from: this.from, to: this.to, mergeBase: this.mergeBase };
    const dir = this.scope === 'element' && this.o.element ? this.o.element.dir : this.ctx.model().dir;
    let diff: DocDiff | null = null;
    let error = '';
    try {
      diff = await rpc.call<DocDiff>('vdd/docDiff', { dir, scope: this.scope === 'all' ? 'all' : 'dir', range });
    } catch (e) {
      error = (e as Error).message;
    }
    this.busy = false;
    if (this.closed) return;
    // Outdated already: what is shown stays until the next result.
    if (this.again) return this.load();
    this.diff = diff;
    this.error = error;
    this.made = new Date().toLocaleTimeString(this.de ? 'de' : 'en');
    this.main.removeAttribute('aria-busy');
    // An editor opened while waiting keeps its element.
    if (!this.editing) this.draw();
  }

  private choose(from: Point, to: Point): void {
    this.from = from;
    this.to = to;
    last = { from, to };
    this.diff = null;
    this.at = -1;
    void this.load();
  }

  // ------------------------------------------------------------------- bars

  private pointLabel(p: Point): string {
    if (p === 'worktree') return this.t('Working tree', 'Arbeitsstand');
    if ('day' in p) return dayText(p.day, this.de);
    return p.rev === 'HEAD' ? this.t('Last commit', 'Letzter Commit') : p.rev;
  }

  private stateText(s: StateInfo): string {
    if (s.worktree) return this.t('Working tree, also what is not committed', 'Arbeitsstand, auch noch nicht Committetes');
    if (!s.short) return this.t('before the first commit', 'vor dem ersten Commit');
    return `${s.short} · ${dayText(s.date ?? '', this.de)} · ${s.subject ?? ''}`;
  }

  /** Runs `fn` after an edit in progress was saved. */
  private button(label: string, fn: () => void, attrs: Record<string, string> = {}): HTMLButtonElement {
    const b = h('button', attrs, label);
    b.addEventListener('click', async () => {
      if (await this.save()) fn();
    });
    return b;
  }

  private drawBar(): void {
    const { t } = this;
    const point = (which: 'from' | 'to') => {
      const b = this.button(`${this.pointLabel(this[which])} ▾`, () => this.pick(which), { class: `vdd-compare-point vdd-compare-${which}` });
      return h('label', {}, which === 'from' ? t('From', 'Von') : t('To', 'Bis'), b);
    };
    const scope = h('select', { class: 'vdd-compare-scope', 'aria-label': t('Scope', 'Umfang') });
    const option = (value: string, text: string) => scope.append(h('option', { value }, text));
    option('document', t('This document', 'Dieses Dokument'));
    if (this.o.element && this.o.element.depth > 0) option('element', this.o.element.name);
    option('all', t('All documents', 'Alle Dokumente'));
    scope.value = this.scope;
    scope.addEventListener('change', async () => {
      if (!(await this.save())) {
        scope.value = this.scope;
        return;
      }
      this.scope = scope.value as typeof this.scope;
      this.diff = null;
      void this.load();
    });
    const toggle = (label: string, options: [string, boolean, string][], value: boolean, set: (v: boolean) => void, off = '') => {
      const g = h('div', { class: 'vdd-compare-toggle', role: 'group', 'aria-label': label });
      for (const [text, v, cls] of options) {
        const b = this.button(
          text,
          () => {
            set(v);
            rpc.storeCompareView(display);
            this.draw();
          },
          { class: cls + (v === value ? ' vdd-on' : ''), 'aria-pressed': String(v === value) },
        );
        if (off && v) {
          b.disabled = true;
          b.title = off;
        }
        g.append(b);
      }
      return g;
    };
    this.bar.replaceChildren(
      h('strong', {}, t('Compare changes', 'Änderungen vergleichen')),
      point('from'),
      '→',
      point('to'),
      scope,
      this.button('⟳', () => void this.load(), { class: 'vdd-compare-reload', title: t('Compare again: the comparison is a snapshot', 'Neu vergleichen: Der Vergleich ist eine Momentaufnahme'), 'aria-label': t('Compare again', 'Neu vergleichen') }),
      h('span', { class: 'vdd-compare-space' }),
      toggle(
        t('Arrangement', 'Anordnung'),
        [
          [t('Continuous', 'Fortlaufend'), false, 'vdd-compare-unified'],
          [t('Side by side', 'Nebeneinander'), true, 'vdd-compare-split'],
        ],
        this.split,
        (v) => (display.split = v),
        this.narrow ? t('The window is too narrow.', 'Das Fenster ist zu schmal.') : '',
      ),
      toggle(
        t('Text', 'Text'),
        [
          [t('Formatted', 'Formatiert'), false, 'vdd-compare-formatted'],
          [t('Source', 'Quelltext'), true, 'vdd-compare-source'],
        ],
        display.source,
        (v) => (display.source = v),
      ),
      this.button(t('Save report…', 'Bericht speichern…'), () => void this.report(), { class: 'vdd-compare-report', title: t('What is shown as HTML file', 'Das Angezeigte als HTML-Datei') }),
      this.button(t('Close', 'Schließen'), () => this.close(), { class: 'vdd-compare-close', title: 'Esc' }),
    );
  }

  private drawInfo(): void {
    const { t, diff } = this;
    this.info.replaceChildren();
    this.chips.replaceChildren();
    if (!diff) return;
    this.info.append(h('span', {}, `${this.stateText(diff.from)}  →  ${this.stateText(diff.to)}`), h('span', { class: 'vdd-hint vdd-compare-made' }, t(`compared at ${this.made}`, `verglichen um ${this.made}`)));
    if (diff.diverged) {
      const box = h('input', { type: 'checkbox' });
      box.checked = this.mergeBase;
      box.addEventListener('change', async () => {
        if (!(await this.save())) {
          box.checked = this.mergeBase;
          return;
        }
        this.mergeBase = box.checked;
        void this.load();
      });
      this.info.append(h('label', { class: 'vdd-compare-base', title: t('The branches diverged: leaves out what changed only in the older state.', 'Die Branches sind auseinandergelaufen: lässt weg, was sich nur im älteren Stand geändert hat.') }, box, t('only since the common base', 'nur seit der gemeinsamen Basis')));
    }
    if (!diff.to.worktree) {
      this.info.append(
        h('span', { class: 'vdd-hint' }, t('Read only: the newer state is a commit.', 'Schreibgeschützt: Der neuere Stand ist ein Commit.')),
        this.button(t('Switch to the working tree', 'Zum Arbeitsstand wechseln'), () => this.choose(this.from, 'worktree'), { class: 'vdd-linkbutton vdd-compare-worktree' }),
      );
    }
    const list = (names: string[]) => names.join(', ');
    if (diff.notCompared.imported.length) this.info.append(h('span', { class: 'vdd-hint', title: list(diff.notCompared.imported) }, t(`${diff.notCompared.imported.length} imported documents not compared`, `${diff.notCompared.imported.length} importierte Dokumente nicht verglichen`)));
    if (diff.notCompared.generated.length) this.info.append(h('span', { class: 'vdd-hint', title: list(diff.notCompared.generated) }, t(`${diff.notCompared.generated.length} generated elements not compared`, `${diff.notCompared.generated.length} generierte Elemente nicht verglichen`)));
    for (const [c, en, de] of CHANGES) {
      const n = diff.counts[c];
      if (!n) continue;
      const on = !this.hidden.has(c);
      this.chips.append(
        this.button(
          `${t(en, de)} ${n}`,
          () => {
            if (on) this.hidden.add(c);
            else this.hidden.delete(c);
            this.draw();
          },
          { class: `vdd-compare-chip${on ? ' vdd-on' : ''}`, 'aria-pressed': String(on), 'data-change': c },
        ),
      );
    }
  }

  // ------------------------------------------------------------ choose states

  private pick(which: 'from' | 'to'): void {
    const { t } = this;
    modal((close) => {
      const done = (p: Point) => {
        close();
        if (which === 'from') this.choose(p, this.to);
        else this.choose(this.from, p);
        this.overlay.focus();
      };
      const input = h('input', { type: 'text', class: 'vdd-compare-search', placeholder: t('Tag, branch, commit or date (2026-12-01)', 'Tag, Branch, Commit oder Datum (01.12.2026)') });
      const date = h('input', { type: 'date', 'aria-label': t('Date', 'Datum') });
      date.addEventListener('change', () => date.value && done({ day: date.value }));
      const results = h('div', { class: 'vdd-compare-refs' });
      const entry = (name: string, hint: string, p: Point) => {
        const b = h('button', { class: 'vdd-result' }, name, h('span', { class: 'vdd-hint' }, hint));
        b.addEventListener('click', () => done(p));
        return b;
      };
      const typed = (): Point | null => {
        const s = input.value.trim();
        return !s ? null : DAY.test(s) ? { day: s } : { rev: s };
      };
      const show = () => {
        const q = input.value.trim().toLowerCase();
        results.replaceChildren();
        const p = typed();
        if (p) {
          const day = typeof p === 'object' && 'day' in p;
          results.append(entry(input.value.trim(), day ? (which === 'from' ? t('since the beginning of the day', 'ab Beginn des Tages') : t('until the end of the day', 'bis Ende des Tages')) : t('as entered', 'wie eingegeben'), p));
        } else {
          if (which === 'to') results.append(entry(t('Working tree', 'Arbeitsstand'), t('also what is not committed; can be edited', 'auch noch nicht Committetes; bearbeitbar'), 'worktree'));
          results.append(entry(t('Last commit', 'Letzter Commit'), 'HEAD', { rev: 'HEAD' }));
        }
        const groups: [string, Ref[]][] = [
          [t('Tags', 'Tags'), this.refs?.tags ?? []],
          [t('Branches', 'Branches'), this.refs?.branches ?? []],
          [t('Commits', 'Commits'), this.refs?.commits ?? []],
        ];
        for (const [title, refs] of groups) {
          const found = refs.filter((r) => !q || `${r.name} ${r.subject} ${r.date.slice(0, 10)} ${dayText(r.date, this.de)}`.toLowerCase().includes(q)).slice(0, title === 'Commits' ? 100 : 30);
          if (!found.length) continue;
          results.append(h('div', { class: 'vdd-form-group-head' }, title), ...found.map((r) => entry(r.name, `${dayText(r.date, this.de)} · ${r.subject}`, { rev: r.name })));
        }
      };
      input.addEventListener('input', show);
      input.addEventListener('keydown', (e) => {
        const p = typed();
        if (e.key === 'Enter' && p) {
          e.preventDefault();
          done(p);
        }
      });
      show();
      // New tags and commits show up without opening the comparison again.
      rpc
        .call<typeof this.refs>('vdd/gitRefs', { dir: this.ctx.model().dir })
        .then((r) => {
          this.refs = r;
          show();
        })
        .catch((e: Error) => results.append(h('div', { class: 'vdd-error' }, e.message)));
      const cancel = h('button', {}, t('Cancel', 'Abbrechen'));
      cancel.addEventListener('click', () => {
        close();
        this.overlay.focus();
      });
      return h(
        'div',
        { class: 'vdd-compare-pick' },
        h('h2', {}, which === 'from' ? t('Older state', 'Älterer Stand') : t('Newer state', 'Neuerer Stand')),
        h('div', { class: 'vdd-row' }, input, date),
        results,
        h('div', { class: 'vdd-buttons' }, cancel),
      );
    });
  }

  // --------------------------------------------------------------- elements

  private draw(): void {
    const { t, diff } = this;
    const top = this.main.scrollTop;
    this.wasSplit = this.split;
    this.drawBar();
    this.drawInfo();
    this.cards = [];
    this.pictures = [];
    this.list.replaceChildren();
    this.main.replaceChildren();
    this.main.classList.toggle('vdd-compare-two', this.split);
    if (!diff) {
      this.main.append(h('p', { class: 'vdd-error' }, this.error));
      return;
    }
    if (this.split && diff.documents.length) this.main.append(h('div', { class: 'vdd-compare-heads' }, h('div', {}, `${t('Old', 'Alt')}: ${this.pointLabel(this.from)}`), h('div', {}, `${t('New', 'Neu')}: ${this.pointLabel(this.to)}`)));
    for (const doc of diff.documents) {
      const shown = doc.elements.filter((e) => e.changes.some((c) => !this.hidden.has(c)));
      if (!shown.length) continue;
      if (diff.documents.length > 1) {
        this.list.append(h('div', { class: 'vdd-form-group-head' }, doc.name));
        this.main.append(h('h2', { class: 'vdd-compare-doc' }, doc.name));
      }
      for (const e of shown) {
        const i = this.cards.length;
        const card = this.card(e);
        const entry = h('button', { class: 'vdd-compare-entry', title: (e.new ?? e.old)!.aliasPath }, this.sign(e), h('span', {}, this.title(e)));
        entry.addEventListener('click', () => this.goto(i));
        this.cards.push({ e, card, entry });
        this.list.append(entry);
        this.main.append(card);
      }
    }
    if (!this.cards.length) this.main.append(h('p', { class: 'vdd-hint vdd-compare-none' }, diff.documents.length ? t('Every kind of change is switched off.', 'Alle Arten von Änderungen sind ausgeblendet.') : t('No changes.', 'Keine Änderungen.')));
    this.main.scrollTop = top;
    this.follow();
    // Redrawing removed the focused button: shortcuts must not reach the document.
    if (!document.activeElement || document.activeElement === document.body) this.overlay.focus();
  }

  private sign(e: Element): HTMLElement {
    const only = e.changes.every((c) => c === 'moved' || c === 'renamed');
    const [text, kind] = e.changes.includes('new') ? ['+', 'new'] : e.changes.includes('deleted') ? ['−', 'deleted'] : only ? ['↷', 'moved'] : ['±', 'changed'];
    return h('span', { class: `vdd-compare-sign vdd-compare-sign-${kind}` }, text);
  }

  /** Name with ID; an element named only by its alias (`Txt`) says where it is. */
  private title(e: Element): string {
    if (e.id) return e.id === e.name ? e.id : `${e.id} ${e.name}`;
    const place = (e.new ?? e.old)!;
    return place.parent && place.aliasPath.split('/').pop() === e.name ? `${place.parent} › ${e.name}` : e.name;
  }

  /** The element in the open document. */
  private fragment(e: Element): DocFragment | undefined {
    if (!e.new?.dir) return undefined;
    return this.ctx.model().fragments.find((f) => (e.urn ? f.urn === e.urn : f.aliasPath === e.new!.aliasPath));
  }

  /** The fragment if its content may be changed here. */
  private editable(e: Element): DocFragment | undefined {
    const f = this.diff?.to.worktree ? this.fragment(e) : undefined;
    return f && !f.imported && !f.generated && !f.yamlSource ? f : undefined;
  }

  private card(e: Element): HTMLElement {
    const { t } = this;
    const shows = (c: Change) => !this.hidden.has(c);
    const content = h('div', { class: 'vdd-compare-content' });
    const kinds = CHANGES.filter(([c]) => e.changes.includes(c)).map(([, en, de]) => t(en, de));
    const actions = h('span', { class: 'vdd-compare-actions' });
    const f = this.editable(e);
    const text = e.newBody?.text;
    if (f && text !== null && text !== undefined) actions.append(this.button(t('Edit', 'Bearbeiten'), () => this.edit(e, content), { class: 'vdd-linkbutton vdd-compare-do-edit' }));
    if (f && e.old && e.oldBody && (e.changes.includes('text') || e.changes.includes('object'))) {
      actions.append(this.button(t('← Restore old content', '← Alten Stand übernehmen'), () => void this.restore(e), { class: 'vdd-linkbutton vdd-compare-restore', title: t('Replaces the content of this element with the old one; can be undone.', 'Ersetzt den Inhalt dieses Elements durch den alten; lässt sich rückgängig machen.') }));
    }
    if (e.new?.dir) actions.append(this.button(t('Open in the editor', 'Im Editor öffnen'), () => this.open(e), { class: 'vdd-linkbutton vdd-compare-open' }));
    const card = h('section', { class: 'vdd-compare-card' }, h('header', {}, this.sign(e), h('strong', {}, this.title(e)), h('span', { class: 'vdd-hint' }, kinds.join(', ')), actions));
    const notes = this.notes(e);
    if (notes.length) card.append(h('ul', { class: 'vdd-compare-notes' }, ...notes.map((n) => h('li', {}, n))));
    if ((e.oldBody || e.newBody) && ['new', 'deleted', 'text', 'object'].some((c) => e.changes.includes(c as Change) && shows(c as Change))) {
      this.fill(e, content);
      card.append(content);
    }
    if (shows('meta') && e.meta.length) {
      const table = h('table', { class: 'vdd-compare-meta' });
      for (const m of e.meta) {
        const value = (v: string | null, tag: 'del' | 'ins', cls: string) => h('td', {}, v === null ? h('span', { class: 'vdd-hint' }, '–') : h(tag, { class: cls }, v));
        table.append(h('tr', {}, h('th', {}, m.key), e.old ? value(m.old, 'del', 'vdd-del') : null, e.new ? value(m.new, 'ins', 'vdd-ins') : null));
      }
      card.append(table);
    }
    if (shows('relations') && e.relations.length) {
      card.append(
        h(
          'ul',
          { class: 'vdd-compare-relations' },
          ...e.relations.map((r) => h('li', {}, h(r.added ? 'ins' : 'del', { class: r.added ? 'vdd-ins' : 'vdd-del' }, `${r.added ? '+' : '−'} ${r.rel}: ${r.name ?? r.urn}`), r.rev ? h('span', { class: 'vdd-hint' }, ` rev ${r.rev.slice(0, 8)}`) : null)),
        ),
      );
    }
    if (shows('comments')) {
      for (const c of e.comments) card.append(h('div', { class: 'vdd-compare-comment' }, h('span', { class: 'vdd-hint' }, `${t('Comment', 'Kommentar')} ${c.name}`), this.lines(c.old ?? '', c.new ?? '', false)));
    }
    if (shows('files') && e.files.length) card.append(h('p', { class: 'vdd-hint' }, `${t('Further files', 'Weitere Dateien')}: ${e.files.join(', ')}`));
    return card;
  }

  private notes(e: Element): string[] {
    const { t } = this;
    const out: string[] = [];
    if (e.old && e.new && e.changes.includes('moved')) {
      const own = t('own document', 'eigenes Dokument');
      if (e.old.parent !== e.new.parent) out.push(`${t('Moved', 'Verschoben')}: ${e.old.parent ?? own} → ${e.new.parent ?? own}`);
      else out.push(`${t('Moved', 'Verschoben')}: ${e.old.path} → ${e.new.path}`);
    }
    if (e.old && e.new && e.changes.includes('renamed')) out.push(`${t('Renamed', 'Umbenannt')}: ${e.old.path.split('/').pop()} → ${e.new.path.split('/').pop()}`);
    const names = (l: Relative[]) => l.map((r) => r.name ?? r.urn).join(', ');
    if (e.predecessors.length) out.push(`${t('Comes from', 'Hervorgegangen aus')}: ${names(e.predecessors)}`);
    if (e.successors.length) out.push(`${t('Continues in', 'Geht auf in')}: ${names(e.successors)}`);
    return out;
  }

  // ---------------------------------------------------------------- content

  /** Draws the content of an element; also after an edit was cancelled. */
  private fill(e: Element, box: HTMLElement): void {
    const { t } = this;
    const a = e.oldBody;
    const b = e.newBody;
    box.replaceChildren();
    const binary = [a, b].some((x) => x && x.text === null);
    if (binary) box.append(this.columns(this.object(e, a, e.old, 'old'), this.object(e, b, e.new, 'new'), true));
    else if (display.source) box.append(this.lines(a?.text ?? '', b?.text ?? '', this.split));
    else {
      const old = this.formatted(a);
      const neu = this.formatted(b);
      const merged = mergeDom(old, neu);
      if (!hasChanges(merged)) {
        // Only what the formatted text does not show, such as link definitions or placeholders.
        const hint =
          a && b
            ? t('The formatted text is the same; the source differs:', 'Der formatierte Text ist gleich; der Quelltext unterscheidet sich:')
            : (a ?? b)?.text?.trim()
              ? t('The formatted text shows nothing; the source:', 'Formatiert ist nichts zu sehen; der Quelltext:')
              : t('Without content.', 'Ohne Inhalt.');
        box.append(h('p', { class: 'vdd-hint' }, hint), this.lines(a?.text ?? '', b?.text ?? '', this.split));
      } else if (this.split) {
        const column = (side: 'old' | 'new', body: Body | null) => {
          const c = h('div', { class: 'vdd-compare-text' });
          if (body) c.append(sideOf(merged, side));
          return c;
        };
        box.append(this.columns(column('old', a), column('new', b), false));
      } else {
        const text = h('div', { class: 'vdd-compare-text' });
        text.append(merged);
        box.append(text);
      }
    }
    if (a && b && a.file !== b.file) box.prepend(h('p', { class: 'vdd-hint' }, `${a.file} → ${b.file}`));
    // The new side is edited where it stands.
    const side = box.querySelector<HTMLElement>(':scope > .vdd-compare-columns > :last-child, :scope > .vdd-compare-lines-two');
    if (side && !binary && this.editable(e) && b) {
      side.classList.add('vdd-compare-editable');
      side.title = t('Click to edit', 'Zum Bearbeiten klicken');
      side.addEventListener('click', async (ev) => {
        const at = caretAt(ev.clientX, ev.clientY);
        const old = (ev.target as HTMLElement).closest('.vdd-compare-left');
        if (old || !document.getSelection()?.isCollapsed) return;
        if (await this.save()) this.edit(e, box, at, ev.clientY);
      });
    }
  }

  private columns(left: HTMLElement, right: HTMLElement, always: boolean): HTMLElement {
    left.classList.add('vdd-compare-left');
    return h('div', { class: `vdd-compare-columns${always && !this.split ? ' vdd-compare-loose' : ''}` }, left, right);
  }

  /** Links of a text with the names of today, also for an old text. */
  private links(text: string): DocLink[] {
    const m = this.ctx.model();
    const out: DocLink[] = [];
    for (const [, label, raw] of text.matchAll(/^ {0,3}\[([^\]]+)\]:\s*(\S+)/gm)) {
      const urn = /urn:[^\s/?#]+/.exec(raw)?.[0];
      if (!urn) continue;
      const known = m.fragments.flatMap((f) => f.links).find((l) => l.targetUrn === urn && l.resolved);
      const target = m.fragments.find((f) => f.urn === urn);
      out.push({
        ...(known ?? { kind: 'text', file: '', start: { line: 0, col_utf16: 0, byte: 0 }, end: { line: 0, col_utf16: 0, byte: 0 }, rel: null, targetLabel: null, targetKind: null, targetName: target?.name ?? null }),
        raw,
        label,
        targetUrn: urn,
        resolved: !!(known ?? target),
      } as DocLink);
    }
    return out;
  }

  private formatted(b: Body | null): HTMLElement {
    const root = h('div');
    if (!b?.text) return root;
    root.append(renderBody(b.file, b.text, this.links(b.text), { t: this.t }));
    // The target counts as difference, but nothing leads out of the comparison.
    root.querySelectorAll('a').forEach((a) => {
      a.setAttribute('data-to', a.dataset.urn ?? a.getAttribute('href') ?? '');
      a.removeAttribute('href');
    });
    return root;
  }

  private lines(a: string, b: string, split: boolean): HTMLElement {
    const table = h('table', { class: `vdd-compare-lines${split ? ' vdd-compare-lines-two' : ''}` });
    const cell = (s: { parts: Part[] } | undefined, op: string, side: 'left' | 'right') => {
      const td = h('td', { class: `vdd-compare-${side} ${!s || op === ' ' ? '' : side === 'left' ? 'vdd-diff-del' : 'vdd-diff-add'}` });
      for (const p of s?.parts ?? []) td.append(p.changed ? h(side === 'left' ? 'del' : 'ins', { class: side === 'left' ? 'vdd-del' : 'vdd-ins' }, p.text) : p.text);
      return td;
    };
    const no = (n: number | undefined, side: string) => h('td', { class: `vdd-compare-no vdd-compare-${side}` }, n ? String(n) : '');
    const rows = lineRows(a, b);
    if (split) for (const r of rows) table.append(h('tr', {}, no(r.old?.line, 'left'), cell(r.old, r.op, 'left'), no(r.new?.line, 'right'), cell(r.new, r.op, 'right')));
    else {
      for (let i = 0; i < rows.length; ) {
        if (rows[i].op === ' ') {
          table.append(h('tr', {}, no(rows[i].old?.line, 'left'), no(rows[i].new?.line, 'right'), cell(rows[i].new, ' ', 'right')));
          i++;
          continue;
        }
        let end = i;
        while (end < rows.length && rows[end].op !== ' ') end++;
        const run = rows.slice(i, end);
        for (const r of run) if (r.old) table.append(h('tr', {}, no(r.old.line, 'left'), no(undefined, 'right'), cell(r.old, '-', 'left')));
        for (const r of run) if (r.new) table.append(h('tr', {}, no(undefined, 'left'), no(r.new.line, 'right'), cell(r.new, '+', 'right')));
        i = end;
      }
    }
    return table;
  }

  /** Picture of one side, loaded from its state. */
  private object(e: Element, b: Body | null, place: Place | null, side: 'old' | 'new'): HTMLElement {
    const { t } = this;
    const box = h('figure', { class: `vdd-compare-object vdd-compare-object-${side}` });
    if (!b || !place) {
      box.append(h('span', { class: 'vdd-hint' }, '–'));
      return box;
    }
    box.append(h('figcaption', { class: 'vdd-hint' }, `${side === 'old' ? t('Old', 'Alt') : t('New', 'Neu')}: ${b.file}`));
    if (b.text !== null) box.append(h('pre', {}, b.text));
    else if (isPicture(b.file.split('.').pop() ?? '')) {
      this.pictures.push(
        this.load64(b, place, side)
          .then((o) => box.append(h('img', { src: `data:${o.mime};base64,${o.data}`, alt: e.name })))
          .catch((x: Error) => box.append(h('span', { class: 'vdd-error' }, x.message))),
      );
    }
    return box;
  }

  private load64(b: Body, place: Place, side: 'old' | 'new'): Promise<{ mime: string; data: string }> {
    const s = this.diff![side === 'old' ? 'from' : 'to'];
    const commit = s.worktree ? null : s.commit;
    const path = `${place.path}/${b.file}`;
    const read = () => rpc.call<{ mime: string; data: string }>('vdd/diffObject', { dir: this.ctx.model().dir, commit, path });
    if (!commit) return read();
    // A commit never changes: redrawing needs no Git.
    const id = `${commit}:${path}`;
    let object = this.objects.get(id);
    if (!object) {
      object = read();
      this.objects.set(id, object);
      object.catch(() => this.objects.delete(id));
    }
    return object;
  }

  // ----------------------------------------------------------------- editing

  /** Whether the element still has the text that is shown. */
  private unchanged(f: DocFragment, text: string): boolean {
    const now = f.content.kind === 'object' ? f.objectSource : f.source;
    return (now ?? '').replace(/\r\n/g, '\n') === text;
  }

  /** The snapshot is outdated for an element about to be changed: compares again. */
  private outdated(f: DocFragment, text: string | null | undefined): boolean {
    if (text === null || text === undefined || this.unchanged(f, text)) return false;
    toast(this.t('The element was changed meanwhile; compared again.', 'Das Element wurde inzwischen geändert; neu verglichen.'));
    void this.load();
    return true;
  }

  private edit(e: Element, box: HTMLElement, at: Caret | null = null, y = 0): void {
    const { t } = this;
    const f = this.editable(e);
    const text = e.newBody?.text;
    if (!f || text === null || text === undefined || !box.isConnected || this.outdated(f, text)) return;
    const formatted = !display.source && e.newBody!.file === 'text.md';
    const save = () => void this.save();
    const editor = formatted ? markdownEditor(text, this.links(text), save) : sourceEditor(text);
    this.editing = { e, editor, base: text };
    const done = h('button', { class: 'vdd-primary vdd-compare-save', title: this.de ? 'Strg+Enter' : 'Ctrl+Enter' }, t('Save', 'Speichern'));
    done.addEventListener('click', save);
    const cancel = h('button', { title: 'Esc' }, t('Cancel', 'Abbrechen'));
    cancel.addEventListener('click', () => this.cancel());
    const pane = h('div', { class: 'vdd-compare-editor' }, h('div', { class: 'vdd-compare-text' }, editor.dom), h('div', { class: 'vdd-buttons' }, cancel, done));
    const columns = box.querySelector<HTMLElement>(':scope > .vdd-compare-columns');
    if (this.split) {
      // The old side stays beside the editor.
      const left = columns?.firstElementChild as HTMLElement | null;
      const old = left ?? h('div', { class: 'vdd-compare-text' }, display.source ? h('pre', {}, e.oldBody?.text ?? '') : this.formatted(e.oldBody));
      box.replaceChildren(this.columns(old, pane, false));
    } else box.replaceChildren(pane);
    // The clicked line stays where it is.
    const top = editor.focus(at);
    if (top !== null) this.main.scrollTop += top - y + 10;
  }

  /** Ends editing without a change. */
  private cancel(): void {
    this.editing?.editor.destroy();
    this.editing = null;
    this.draw();
    this.overlay.focus();
  }

  /** Saves the element being edited; false if that failed and it stays open. */
  private async save(): Promise<boolean> {
    const { t, editing } = this;
    if (!editing) return true;
    const text = editing.editor.text();
    if (text === editing.base) {
      this.cancel();
      return true;
    }
    const f = this.editable(editing.e);
    if (!f || !this.unchanged(f, editing.base)) {
      toast(t('The element was changed elsewhere meanwhile. Copy your text and cancel.', 'Das Element wurde inzwischen an anderer Stelle geändert. Text kopieren und abbrechen.'), true);
      return false;
    }
    if (!(await this.execute([[join(f.dir, editing.e.newBody!.file), text]]))) return false;
    editing.editor.destroy();
    if (this.editing === editing) this.editing = null;
    this.overlay.focus();
    void this.load();
    return true;
  }

  private async execute(files: [string, string][], deletes: string[] = [], data?: { path: string; data: string }): Promise<boolean> {
    const plan = filesPlan(files, deletes);
    if (data) (plan.creates as unknown[]).push({ path: data.path, text: null, data: data.data });
    try {
      await rpc.execute(plan);
      this.undoable++;
      return true;
    } catch (e) {
      toast((e as Error).message, true);
      return false;
    }
  }

  /** Takes over the old content of an element. */
  private async restore(e: Element): Promise<void> {
    const { t } = this;
    const f = this.editable(e);
    const b = e.oldBody;
    if (!f || !b || !e.old || this.outdated(f, e.newBody?.text)) return;
    const target = join(f.dir, b.file);
    const deletes = e.newBody && e.newBody.file !== b.file ? [join(f.dir, e.newBody.file)] : [];
    let ok = false;
    if (b.text !== null) ok = await this.execute([[target, b.text]], deletes);
    else {
      try {
        ok = await this.execute([], deletes, { path: target, data: (await this.load64(b, e.old, 'old')).data });
      } catch (x) {
        toast((x as Error).message, true);
      }
    }
    if (!ok) return;
    toast(t('Old content restored.', 'Alter Stand übernommen.'), false, { label: t('Undo', 'Rückgängig'), run: () => void this.undo() });
    void this.load();
  }

  private async undo(): Promise<void> {
    const { t } = this;
    if (!this.undoable) {
      toast(t('Nothing was changed in the comparison.', 'Im Vergleich wurde nichts geändert.'));
      return;
    }
    this.undoable--;
    try {
      await rpc.undoStructure();
      toast(t('Change undone.', 'Änderung rückgängig gemacht.'));
    } catch (e) {
      toast((e as Error).message, true);
    }
    if (current === this) void this.load();
  }

  private open(e: Element): void {
    const f = this.fragment(e);
    const index = f ? this.ctx.model().fragments.indexOf(f) : -1;
    this.close();
    if (index >= 0) this.ctx.jump(index);
    else if (e.new?.dir) this.ctx.openFragment(e.new.dir);
  }

  /** Saves what is shown as one HTML file. */
  private async report(): Promise<void> {
    const { t, diff } = this;
    if (!diff) return;
    await Promise.all(this.pictures);
    const m = this.ctx.model();
    const name = this.scope === 'all' ? t('All documents', 'Alle Dokumente') : this.scope === 'element' && this.o.element ? this.o.element.name : m.name;
    const title = `${t('Changes', 'Änderungen')}: ${name}`;
    const main = this.main.cloneNode(true) as HTMLElement;
    main.querySelectorAll('.vdd-compare-actions, .vdd-compare-heads').forEach((x) => x.remove());
    main.querySelectorAll('[title]').forEach((x) => x.removeAttribute('title'));
    main.removeAttribute('tabindex');
    const shown = CHANGES.filter(([c]) => diff.counts[c]).map(([c, en, de]) => `${t(en, de)}: ${diff.counts[c]}${this.hidden.has(c) ? ` (${t('hidden', 'ausgeblendet')})` : ''}`);
    const state = (p: Point, s: StateInfo) => (s.worktree ? this.stateText(s) : `${this.pointLabel(p)} (${this.stateText(s)})`);
    const left = [...diff.notCompared.imported, ...diff.notCompared.generated];
    const body = h(
      'body',
      {},
      h('h1', {}, title),
      h('p', {}, `${t('From', 'Von')}: ${state(this.from, diff.from)}`, h('br'), `${t('To', 'Bis')}: ${state(this.to, diff.to)}`),
      this.mergeBase && diff.diverged ? h('p', {}, t('Only the changes since the common base.', 'Nur die Änderungen seit der gemeinsamen Basis.')) : null,
      h('p', {}, shown.join(' · ')),
      left.length ? h('p', { class: 'vdd-hint' }, `${t('Not compared (imported or generated)', 'Nicht verglichen (importiert oder generiert)')}: ${left.join(', ')}`) : null,
      main,
    );
    const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
    const html = `<!DOCTYPE html>\n<html lang="${this.de ? 'de' : 'en'}">\n<head>\n<meta charset="UTF-8">\n<title>${esc(title)}</title>\n<style>${REPORT_CSS}</style>\n</head>\n${body.outerHTML}\n</html>\n`;
    try {
      if (await rpc.saveHtml(`${m.alias}-${t('changes', 'Aenderungen')}.html`, html)) toast(t('Report saved.', 'Bericht gespeichert.'));
    } catch (e) {
      toast((e as Error).message, true);
    }
  }

  // -------------------------------------------------------------- navigation

  private goto(i: number): void {
    const c = this.cards[i];
    if (!c) return;
    c.card.scrollIntoView({ block: 'start' });
    this.mark(i);
  }

  private mark(i: number): void {
    this.cards[this.at]?.entry.classList.remove('vdd-current');
    this.at = i;
    const entry = this.cards[i]?.entry;
    entry?.classList.add('vdd-current');
    entry?.scrollIntoView({ block: 'nearest' });
  }

  /** The list follows the text. */
  private follow(): void {
    const top = this.main.getBoundingClientRect().top + 60;
    let i = this.cards.findIndex((c) => c.card.getBoundingClientRect().bottom > top);
    // The end of the text: the chosen element may not reach the top.
    if (this.main.scrollTop > 0 && this.main.scrollTop + this.main.clientHeight >= this.main.scrollHeight - 2) i = Math.max(i, this.at);
    if (this.cards.length) this.mark(Math.max(0, i));
  }

  action(id: string): void {
    if (this.editing) return;
    if (id === 'compare.next') this.goto(Math.min(this.cards.length - 1, this.at + 1));
    else if (id === 'compare.prev') this.goto(Math.max(0, this.at - 1));
    else if (id === 'undo') void this.undo();
  }

  private onKey(e: KeyboardEvent): void {
    // Shortcuts of the document must not act behind the comparison.
    e.stopPropagation();
    if (this.editing) {
      if (e.key === 'Escape') this.cancel();
      return;
    }
    if (e.key === 'Escape') {
      void this.leave();
      return;
    }
    const id = keys.actionFor(e, ['global', 'text']);
    if (!id || !(id === 'undo' || id.startsWith('compare.'))) return;
    e.preventDefault();
    this.action(id);
  }
}
