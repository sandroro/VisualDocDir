// Navigation pane: outline of the document with drag and drop and keyboard
// operations (EDT-012, EDT-016), Git markers (COL-002), the fragment
// search over all documents and the list of comments and build annotations
// with a severity filter (EDT-018).
// dd:urn:uuid:4d3cee20-98d2-4531-9174-4b2f3cb2c5f8?rel=implement

import { h } from './dialog';
import { FragmentRef, fragmentSearch } from './search';
import type { Placement } from './structure';
import type { DocAnnotation, DocumentModel, FragmentNumber } from './types';

/** Severity groups of the comment filter (DocDir `log:severity`). */
export type CommentLevel = 'error' | 'warning' | 'note';

export function commentLevel(severity: string | null): CommentLevel {
  if (severity === 'crit' || severity === 'err' || severity === 'error') return 'error';
  if (severity === 'warning') return 'warning';
  return 'note';
}

/** Author and local time of a comment; without both its directory name (EDT-011). */
export function commentInfo(t: (en: string, de: string) => string, a: DocAnnotation): string {
  const time = a.date && /T/.test(a.date) ? new Date(a.date) : null;
  const locale = t('en-GB', 'de-DE');
  // A plain day is no point in time: never shift it into another time zone.
  const date = time && !Number.isNaN(time.getTime()) ? time.toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' }) : a.date;
  return [a.author, date].filter(Boolean).join(' · ') || a.dirName;
}

/**
 * Next (`dir` 1) or previous (-1) fragment with comments after/before `from`,
 * wrapping around; -1 if there is none. Hidden fragments are skipped.
 */
export function nextComment(m: DocumentModel, from: number, dir: 1 | -1, hidden: (i: number) => boolean = () => false): number {
  const n = m.fragments.length;
  for (let step = 1; step <= n; step++) {
    const i = (((from + dir * step) % n) + n) % n;
    if (m.fragments[i].annotations.length && !hidden(i)) return i;
  }
  return -1;
}

export interface NavContext {
  t(en: string, de: string): string;
  model(): DocumentModel | null;
  /** Scrolls to fragment `index` of the open document. */
  jump(index: number): void;
  /** Opens a fragment of another document. */
  openElsewhere(r: FragmentRef): void;
  /** Hidden by the view filter (EDT-014). */
  hidden(index: number): boolean;
  /** Git state of a fragment directory (COL-002). */
  git(dir: string): 'new' | 'modified' | undefined;
  /** Moves or copies fragment `index` relative to `anchor` (EDT-012). */
  move(index: number, anchor: number, placement: Placement, copy: boolean): void;
  /** Keyboard operations on the focused entry; true if handled (EDT-019). */
  keyAction(index: number, e: KeyboardEvent): boolean;
}

export class NavPane {
  readonly dom: HTMLElement;
  private readonly tree: HTMLElement;
  /** Outline entry per fragment index. */
  private entries = new Map<number, HTMLElement>();
  private current = -1;
  /** Collapsed fragment directories; survives re-renders. */
  private collapsed = new Set<string>();
  private touched = new Set<string>();
  /** Show all elements, not only sections. */
  private all = false;
  private dragging = -1;
  /** Comments and build annotations (EDT-018). */
  private readonly comments: HTMLElement;
  private readonly commentsHeading: HTMLElement;
  private level: CommentLevel | 'all' = 'all';

  constructor(private readonly ctx: NavContext) {
    const { t } = ctx;
    const search = fragmentSearch({
      t,
      placeholder: t('Search all documents…', 'In allen Dokumenten suchen…'),
      limit: 30,
      // Hits of the open document first.
      filter: (found) => {
        const here = (r: FragmentRef) => this.indexOf(r.dir) >= 0;
        return [...found.filter(here), ...found.filter((r) => !here(r))];
      },
      hint: (r) => (this.indexOf(r.dir) >= 0 ? '' : t('↗ other document', '↗ anderes Dokument')),
      onPick: (r) => {
        const i = this.indexOf(r.dir);
        if (i >= 0) ctx.jump(i);
        else ctx.openElsewhere(r);
      },
      onEscape: () => search.clear(),
    });
    search.input.classList.add('vdd-nav-search');
    search.results.classList.add('vdd-nav-results');
    this.tree = h('nav', { class: 'vdd-outline', 'aria-label': t('Outline', 'Gliederung') });
    const allBox = h('input', { type: 'checkbox' });
    allBox.addEventListener('change', () => {
      this.all = allBox.checked;
      this.render();
    });
    const filter = h(
      'select',
      { class: 'vdd-comments-filter', title: t('Filter by severity', 'Nach Schweregrad filtern') },
      h('option', { value: 'all' }, t('all', 'alle')),
      h('option', { value: 'error' }, t('errors', 'Fehler')),
      h('option', { value: 'warning' }, t('warnings', 'Warnungen')),
      h('option', { value: 'note' }, t('notes and comments', 'Hinweise und Kommentare')),
    ) as HTMLSelectElement;
    filter.addEventListener('change', () => {
      this.level = filter.value as CommentLevel | 'all';
      this.renderComments();
    });
    this.commentsHeading = h('div', { class: 'vdd-nav-heading vdd-comments-heading' }, t('Comments in the document', 'Kommentare im Dokument'), filter);
    this.comments = h('div', { class: 'vdd-comments', 'aria-label': t('Comments', 'Kommentare') });
    this.dom = h(
      'aside',
      { class: 'vdd-nav', id: 'vdd-nav' },
      search.input,
      search.results,
      h(
        'div',
        { class: 'vdd-nav-heading' },
        t('Outline', 'Gliederung'),
        h('label', { class: 'vdd-nav-all', title: t('Show texts, figures and tables too', 'Auch Texte, Abbildungen und Tabellen zeigen') }, allBox, t('all', 'alle')),
      ),
      this.tree,
      this.commentsHeading,
      this.comments,
      h('div', { class: 'vdd-nav-help' }, t('Drag to move, Ctrl+drag to copy; Alt+arrows, Del, Ctrl+D on the focused entry.', 'Ziehen verschiebt, Strg+Ziehen kopiert; Alt+Pfeile, Entf, Strg+D am gewählten Eintrag.')),
    );
    this.focusSearch = () => {
      search.input.focus();
      search.input.select();
    };
  }

  readonly focusSearch: () => void;

  private indexOf(dir: string): number {
    return this.ctx.model()?.fragments.findIndex((f) => f.dir === dir) ?? -1;
  }

  private shown(kind: string, depth: number): boolean {
    return depth > 0 && (this.all ? kind !== 'table-row' : kind === 'section');
  }

  /** Rebuilds the outline from the model. */
  render(): void {
    const m = this.ctx.model();
    this.tree.textContent = '';
    this.entries.clear();
    if (!m) return;
    const { t } = this.ctx;
    const lists: { depth: number; ul: HTMLElement }[] = [{ depth: 0, ul: h('ul', { class: 'vdd-outline-list' }) }];
    this.tree.append(lists[0].ul);
    const items = m.fragments.map((f, i) => ({ f, i })).filter(({ f, i }) => this.shown(f.kind, f.depth) && !this.ctx.hidden(i));
    items.forEach(({ f, i }, n) => {
      while (lists.length > 1 && lists[lists.length - 1].depth >= f.depth) lists.pop();
      const hasChildren = items[n + 1]?.f.depth > f.depth;
      const li = h('li', { class: 'vdd-outline-item' });
      const toggle = h('button', { class: 'vdd-outline-toggle', tabindex: '-1', 'aria-hidden': 'true' }, hasChildren ? '' : ' ');
      if (!hasChildren) toggle.disabled = true;
      const git = this.ctx.git(f.dir);
      const label = h(
        'button',
        {
          class: `vdd-outline-entry${f.classes.includes('prelim') ? ' vdd-prelim' : ''}${f.kind !== 'section' ? ' vdd-outline-minor' : ''}`,
          title: `${f.name}\n${f.aliasPath}${git ? `\n${git === 'new' ? t('new', 'neu') : t('changed', 'geändert')}` : ''}`,
          'data-index': String(i),
          draggable: 'true',
        },
        h('span', { class: 'vdd-outline-number' }, numberText(f.number)),
        h('span', { class: 'vdd-outline-name' }, f.name),
        git ? h('span', { class: `vdd-git-dot vdd-git-dot-${git}` }, '●') : null,
      );
      label.addEventListener('click', () => this.ctx.jump(i));
      label.addEventListener('keydown', (e) => this.onKey(e, i));
      this.dragAndDrop(label, i, f.depth);
      li.append(toggle, label);
      lists[lists.length - 1].ul.append(li);
      this.entries.set(i, li);
      if (hasChildren) {
        if (!this.touched.has(f.dir) && f.depth > 1) this.collapsed.add(f.dir);
        const ul = h('ul', { class: 'vdd-outline-list' });
        li.append(ul);
        lists.push({ depth: f.depth, ul });
        const apply = () => {
          const closed = this.collapsed.has(f.dir);
          li.classList.toggle('vdd-collapsed', closed);
          toggle.textContent = closed ? '▸' : '▾';
          toggle.title = closed ? t('Expand', 'Aufklappen') : t('Collapse', 'Zuklappen');
        };
        toggle.addEventListener('click', () => {
          this.touched.add(f.dir);
          if (this.collapsed.has(f.dir)) this.collapsed.delete(f.dir);
          else this.collapsed.add(f.dir);
          apply();
        });
        apply();
      }
    });
    if (!items.length) this.tree.append(h('div', { class: 'vdd-hint' }, t('No sections', 'Keine Abschnitte')));
    const cur = this.current;
    this.current = -1;
    this.setCurrent(cur);
    this.renderComments();
  }

  /** Lists the comments and build annotations of the document (EDT-018). */
  private renderComments(): void {
    const m = this.ctx.model();
    const { t } = this.ctx;
    this.comments.textContent = '';
    if (!m) return;
    const rows: { i: number; a: DocAnnotation }[] = [];
    m.fragments.forEach((f, i) => {
      if (this.ctx.hidden(i)) return;
      for (const a of f.annotations) if (this.level === 'all' || commentLevel(a.severity) === this.level) rows.push({ i, a });
    });
    const total = m.fragments.reduce((n, f) => n + f.annotations.length, 0);
    this.commentsHeading.dataset.count = String(total);
    if (!rows.length) {
      this.comments.append(h('div', { class: 'vdd-hint' }, total ? t('None with this severity', 'Keine mit diesem Schweregrad') : t('No comments', 'Keine Kommentare')));
      return;
    }
    const ul = h('ul', { class: 'vdd-comments-list' });
    for (const { i, a } of rows) {
      const f = m.fragments[i];
      const first = a.text.trim().split('\n')[0] || a.dirName;
      const title = `${f.name}\n${commentInfo(t, a)}${a.severity ? ` (${a.severity})` : ''}\n\n${a.text.trim()}`;
      const b = h(
        'button',
        { class: `vdd-comment-entry vdd-sev-${commentLevel(a.severity)}`, title, 'data-index': String(i) },
        h('span', { class: 'vdd-comment-where' }, `${numberText(f.number) || f.name}`),
        h('span', { class: 'vdd-comment-text' }, first),
        a.author || a.date ? h('span', { class: 'vdd-comment-info' }, commentInfo(t, a)) : null,
      );
      b.addEventListener('click', () => this.ctx.jump(i));
      ul.append(h('li', {}, b));
    }
    this.comments.append(ul);
  }

  /** Scrolls the comment list into view. */
  showComments(): void {
    this.commentsHeading.scrollIntoView?.({ block: 'start' });
    (this.comments.querySelector('button') as HTMLElement | null)?.focus();
  }

  private onKey(e: KeyboardEvent, index: number) {
    if (!e.altKey && !e.ctrlKey && !e.metaKey && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      // Plain arrows walk through the visible entries.
      const all = Array.from(this.tree.querySelectorAll<HTMLElement>('.vdd-outline-entry')).filter((x) => x.offsetParent !== null || !x.closest('.vdd-collapsed > ul'));
      const pos = all.indexOf(e.target as HTMLElement);
      all[pos + (e.key === 'ArrowDown' ? 1 : -1)]?.focus();
      e.preventDefault();
      return;
    }
    if (this.ctx.keyAction(index, e)) {
      e.preventDefault();
      e.stopPropagation();
    }
  }


  /** Drop zones: upper quarter before, lower quarter after, middle into. */
  private dragAndDrop(label: HTMLElement, index: number, depth: number) {
    const zone = (e: DragEvent): Placement => {
      const r = label.getBoundingClientRect();
      const y = e.clientY - r.top;
      if (r.height === 0) return 'after';
      if (y < r.height / 4) return 'before';
      if (y > (r.height * 3) / 4) return 'after';
      return 'last-child';
    };
    const clear = () => label.classList.remove('vdd-drop-before', 'vdd-drop-after', 'vdd-drop-into');
    label.addEventListener('dragstart', (e) => {
      this.dragging = index;
      e.dataTransfer?.setData('text/plain', String(index));
      if (e.dataTransfer) e.dataTransfer.effectAllowed = 'copyMove';
    });
    label.addEventListener('dragend', () => (this.dragging = -1));
    label.addEventListener('dragover', (e) => {
      if (this.dragging < 0 || this.dragging === index) return;
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = e.ctrlKey || e.metaKey ? 'copy' : 'move';
      clear();
      const z = zone(e);
      label.classList.add(z === 'before' ? 'vdd-drop-before' : z === 'after' ? 'vdd-drop-after' : 'vdd-drop-into');
    });
    label.addEventListener('dragleave', clear);
    label.addEventListener('drop', (e) => {
      e.preventDefault();
      clear();
      const from = this.dragging >= 0 ? this.dragging : Number(e.dataTransfer?.getData('text/plain'));
      this.dragging = -1;
      if (!(from >= 0) || from === index) return;
      let placement = zone(e);
      // The document root has no siblings.
      if (depth === 0 && placement !== 'last-child') placement = 'first-child';
      this.ctx.move(from, index, placement, e.ctrlKey || e.metaKey);
    });
  }

  /** Marks the outline entry containing fragment `index` and opens its ancestors. */
  setCurrent(index: number): void {
    const m = this.ctx.model();
    if (!m) return;
    let i = index;
    while (i >= 0 && !this.entries.has(i)) i--;
    if (i === this.current) return;
    this.entries.get(this.current)?.classList.remove('vdd-current');
    this.current = i;
    const li = this.entries.get(i);
    if (!li) return;
    li.classList.add('vdd-current');
    for (let p = li.parentElement?.closest('li'); p; p = p.parentElement?.closest('li')) {
      if (p.classList.contains('vdd-collapsed')) (p.querySelector(':scope > .vdd-outline-toggle') as HTMLElement | null)?.click();
    }
    (li.querySelector('.vdd-outline-entry') as HTMLElement).scrollIntoView?.({ block: 'nearest' });
  }
}

function numberText(n: FragmentNumber | null): string {
  return n?.kind === 'section' ? n.number : '';
}
