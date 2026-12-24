// Areas docked beside the text and the layout mode (EDT-024): outline, meta,
// relations and comments at the left, right or bottom edge. Outside the
// layout mode areas only fold; the host stores the layout per user.
// dd:urn:uuid:8d148623-422f-4f03-885c-c25a73b4cd09?rel=implement

import { h } from './dialog';
import type { CommentLevel } from './nav';

const SVG = 'http://www.w3.org/2000/svg';
/** Icons of the areas with a counter, drawn in the text colour: two arrows, speech bubble. */
const ICONS: Record<string, string> = {
  relations: 'M2 5.5h11M10 2.5l3 3-3 3M14 10.5H3M6 7.5l-3 3 3 3',
  comments: 'M2.5 2.5h11v8H7.5l-3 3v-3h-2z',
};

export type Dock = 'left' | 'bottom' | 'right';
export const DOCKS: Dock[] = ['left', 'bottom', 'right'];

/** The stored layout. Areas it does not name (added later) go to their default dock. */
export interface Layout {
  version: 1;
  docks: Record<Dock, string[]>;
  /** Width of the side docks, height of the bottom dock (px). */
  size: Record<Dock, number>;
  /** Share of an area in its dock. */
  weight: Record<string, number>;
  collapsed: string[];
  hidden: string[];
  /** The areas about the fragment are switched off together. */
  infoOff: boolean;
}

export interface Area {
  id: string;
  title: string;
  dom: HTMLElement;
  /** Shows data of the fragment at the cursor (EDT-023). */
  info?: boolean;
}

/** Text width below which a side dock folds to a strip. */
const MIN_TEXT = 480;
const STRIP = 30;
const MIN_SIZE: Record<Dock, number> = { left: 140, right: 200, bottom: 100 };

export function defaultLayout(): Layout {
  return {
    version: 1,
    docks: { left: ['outline'], right: ['meta', 'relations', 'comments'], bottom: [] },
    size: { left: 272, right: 320, bottom: 220 },
    weight: { meta: 1.3 },
    collapsed: [],
    hidden: [],
    infoOff: false,
  };
}

/** A usable layout from stored data: unknown areas are dropped, missing ones added. */
export function readLayout(stored: unknown, ids: string[]): Layout {
  const out = defaultLayout();
  const s = stored as Partial<Layout> | null | undefined;
  if (!s || typeof s !== 'object' || s.version !== 1) return out;
  const known = (v: unknown) => (Array.isArray(v) ? [...new Set(v)].filter((x): x is string => ids.includes(x as string)) : []);
  const placed = new Set<string>();
  const docks: Layout['docks'] = { left: [], bottom: [], right: [] };
  for (const d of DOCKS) {
    docks[d] = known(s.docks?.[d]).filter((id) => !placed.has(id));
    docks[d].forEach((id) => placed.add(id));
    const size = s.size?.[d];
    if (typeof size === 'number' && Number.isFinite(size)) out.size[d] = Math.max(MIN_SIZE[d], size);
  }
  for (const d of DOCKS) docks[d].push(...out.docks[d].filter((id) => !placed.has(id)));
  out.docks = docks;
  for (const id of ids) {
    const w = s.weight?.[id];
    if (typeof w === 'number' && w > 0 && Number.isFinite(w)) out.weight[id] = w;
  }
  out.collapsed = known(s.collapsed);
  out.hidden = known(s.hidden);
  out.infoOff = s.infoOff === true;
  return out;
}

/** Moves area `id` to position `at` of `dock` (counted without the area itself). */
export function place(l: Layout, id: string, dock: Dock, at: number): void {
  for (const d of DOCKS) l.docks[d] = l.docks[d].filter((x) => x !== id);
  l.docks[dock].splice(at, 0, id);
}

const toggled = (list: string[], id: string, on: boolean) => (on ? [...list.filter((x) => x !== id), id] : list.filter((x) => x !== id));
const clone = (l: Layout) => JSON.parse(JSON.stringify(l)) as Layout;

export interface LayoutContext {
  t(en: string, de: string): string;
  /** Stores the layout (host: per user). */
  save(l: Layout): void;
  /** Layout mode switched on or off. */
  mode(on: boolean): void;
  /** Docks were rearranged or resized. */
  changed(): void;
  /** Scrolls to the fragment the info areas show. */
  showCurrent(): void;
}

interface Built {
  dock: Dock;
  dom: HTMLElement;
}

export class LayoutManager {
  /** Bar with the actions of the layout mode, shown instead of the toolbar. */
  readonly bar: HTMLElement;
  private layout: Layout;
  private before: Layout | null = null;
  private readonly counts = new Map<string, { n: number; level: CommentLevel }>();
  private readonly boxes = new Map<string, { box: HTMLElement; toggle: HTMLElement; count: HTMLElement }>();
  private built: Built[] = [];
  /** Side docks folded to a strip in a narrow window. */
  private strips = new Set<Dock>();
  /** Strip opened above the text. */
  private open: Dock | null = null;
  private current = { alias: '', name: '' };
  private readonly hiddenList: HTMLElement;
  private readonly done: HTMLElement;

  constructor(
    private readonly areas: Area[],
    stored: unknown,
    private readonly ctx: LayoutContext,
  ) {
    const { t } = ctx;
    this.layout = readLayout(stored, areas.map((a) => a.id));
    for (const a of areas) this.createBox(a);
    this.hiddenList = h('span', { class: 'vdd-layout-hidden' });
    const button = (label: string, run: () => void, cls = '') => {
      const b = h('button', { type: 'button', class: cls }, label);
      b.addEventListener('click', run);
      return b;
    };
    this.done = button(t('Done (Esc)', 'Fertig (Esc)'), () => this.setMode(false), 'vdd-primary');
    this.bar = h(
      'div',
      { class: 'vdd-layout-bar', role: 'toolbar', 'aria-label': t('Layout mode', 'Layout-Modus') },
      h('b', {}, t('Layout mode', 'Layout-Modus')),
      h('span', { class: 'vdd-layout-help' }, t('Drag areas by their title or use the arrow keys; the blue bars change the size.', 'Bereiche an der Titelzeile ziehen oder mit den Pfeiltasten verschieben; blaue Balken ändern die Größe.')),
      this.hiddenList,
      h('span', { class: 'vdd-layout-space' }),
      button(t('Default layout', 'Standardlayout'), () => {
        this.layout = defaultLayout();
        this.commit();
      }),
      button(t('Discard', 'Verwerfen'), () => {
        if (this.before) this.layout = this.before;
        this.setMode(false);
      }),
      this.done,
    );
    document.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape' || e.defaultPrevented || document.querySelector('.vdd-overlay, .vdd-menu, .vdd-preview')) return;
      if (this.editing) this.setMode(false);
      else if (this.open) this.closeStrip();
      else return;
      e.preventDefault();
    });
    // An area opened from its strip covers the text only until the text is used.
    document.addEventListener('mousedown', (e) => {
      if (this.open && (e.target as Element).closest?.('#editor')) this.closeStrip();
    });
    window.addEventListener('resize', () => this.render());
    this.render();
  }

  get editing(): boolean {
    return this.before !== null;
  }

  private area(id: string): Area {
    return this.areas.find((a) => a.id === id)!;
  }

  private isHidden(id: string): boolean {
    return this.layout.hidden.includes(id) || (!this.editing && this.layout.infoOff && !!this.area(id).info);
  }

  private shown(dock: Dock): string[] {
    return this.layout.docks[dock].filter((id) => !this.isHidden(id));
  }

  private dockOf(id: string): Dock {
    return DOCKS.find((d) => this.layout.docks[d].includes(id))!;
  }

  /** Whether the area can be seen (not hidden, folded away or behind a strip). */
  visible(id: string): boolean {
    const d = this.dockOf(id);
    return !this.isHidden(id) && !this.layout.collapsed.includes(id) && (!this.strips.has(d) || this.open === d);
  }

  /** Whether the area is switched on, even if only as a strip. */
  enabled(id: string): boolean {
    return !this.isHidden(id);
  }

  get infoEnabled(): boolean {
    return this.areas.some((a) => a.info && this.enabled(a.id));
  }

  /** Makes an area visible, wherever it is. */
  reveal(id: string): void {
    this.layout.hidden = toggled(this.layout.hidden, id, false);
    this.layout.collapsed = toggled(this.layout.collapsed, id, false);
    if (this.area(id).info) this.layout.infoOff = false;
    this.commit();
    const d = this.dockOf(id);
    if (this.strips.has(d) && this.open !== d) {
      this.open = d;
      this.render();
    }
  }

  /** Shows or hides one area; behind a strip it opens or closes the strip. */
  toggle(id: string): void {
    if (this.editing) return;
    const d = this.dockOf(id);
    if (this.visible(id) && !this.strips.has(d)) {
      this.layout.hidden = toggled(this.layout.hidden, id, true);
      this.commit();
    } else if (this.visible(id)) this.closeStrip();
    else this.reveal(id);
  }

  /** Shows or hides all areas about the fragment. */
  toggleInfo(): void {
    if (this.editing) return;
    const info = this.areas.filter((a) => a.info).map((a) => a.id);
    if (this.infoEnabled) this.layout.infoOff = true;
    else {
      this.layout.infoOff = false;
      // All hidden one by one: show them again.
      if (!info.some((id) => this.enabled(id))) this.layout.hidden = this.layout.hidden.filter((id) => !info.includes(id));
    }
    this.commit();
  }

  closeStrip(): void {
    if (!this.open) return;
    this.open = null;
    this.render();
  }

  setMode(on: boolean): void {
    if (on === this.editing) return;
    this.open = null;
    if (on) {
      this.before = clone(this.layout);
      this.layout.infoOff = false;
    } else this.before = null;
    document.body.classList.toggle('vdd-layout-mode', on);
    this.ctx.mode(on);
    this.commit();
    if (on) this.done.focus();
  }

  /** Fragment named at the top of the info areas. */
  setCurrent(alias: string, name: string): void {
    this.current = { alias, name };
    for (const { dom } of this.built) this.fillWhere(dom.querySelector('.vdd-dock-where'));
  }

  /** Number in the title of an area (0: none). */
  setCount(id: string, n: number, level: CommentLevel = 'note'): void {
    this.counts.set(id, { n, level });
    this.boxes.get(id)!.count.textContent = n ? String(n) : '';
    document.querySelectorAll<HTMLElement>(`.vdd-area-badge[data-badge="${id}"]`).forEach((b) => this.fillBadge(b, id));
    const box = this.boxes.get(id)!.box;
    this.fillBadge(box.querySelector<HTMLElement>('.vdd-area-badge')!, id);
  }

  /** Highlighted icon with the number for a folded area that is not empty. */
  private badge(id: string): HTMLElement {
    const b = h('span', { class: 'vdd-area-badge', 'data-badge': id });
    this.fillBadge(b, id);
    return b;
  }

  private fillBadge(b: HTMLElement, id: string): void {
    const { n, level } = this.counts.get(id) ?? { n: 0, level: 'note' };
    const icon = ICONS[id];
    b.hidden = !n || !icon;
    b.className = `vdd-area-badge vdd-badge-${level}`;
    b.replaceChildren();
    if (b.hidden) return;
    const svg = document.createElementNS(SVG, 'svg');
    svg.setAttribute('viewBox', '0 0 16 16');
    svg.setAttribute('aria-hidden', 'true');
    const path = document.createElementNS(SVG, 'path');
    path.setAttribute('d', icon);
    svg.append(path);
    b.append(svg, String(n));
  }

  private fillWhere(e: Element | null): void {
    if (!e) return;
    const { alias, name } = this.current;
    e.textContent = '';
    e.append(h('b', {}, alias), h('span', {}, name === alias ? '' : name));
  }

  private commit(): void {
    this.ctx.save(clone(this.layout));
    this.render();
  }

  // --------------------------------------------------------------- areas

  private createBox(a: Area): void {
    const { t } = this.ctx;
    const mark = h('span', { class: 'vdd-area-mark', 'aria-hidden': 'true' });
    const count = h('span', { class: 'vdd-area-count' });
    const toggle = h('button', { type: 'button', class: 'vdd-area-toggle' }, mark, a.title, ' ', count, this.badge(a.id));
    const hide = h('button', { type: 'button', class: 'vdd-area-hide', title: t('Hide', 'Ausblenden'), 'aria-label': t(`Hide ${a.title}`, `${a.title} ausblenden`) }, '✕');
    const head = h('div', { class: 'vdd-area-head' }, h('span', { class: 'vdd-area-grip', 'aria-hidden': 'true' }, '⠿'), toggle, hide);
    const body = h('div', { class: 'vdd-area-body' }, a.dom);
    const box = h('section', { class: 'vdd-area', 'data-area': a.id, 'aria-label': a.title }, head, body);
    this.boxes.set(a.id, { box, toggle, count });

    let dragged = false;
    toggle.addEventListener('click', () => {
      if (dragged) {
        dragged = false;
        return;
      }
      this.layout.collapsed = toggled(this.layout.collapsed, a.id, !this.layout.collapsed.includes(a.id));
      this.commit();
      toggle.focus();
    });
    hide.addEventListener('click', () => {
      this.layout.hidden = toggled(this.layout.hidden, a.id, true);
      this.commit();
      this.done.focus();
    });
    toggle.addEventListener('keydown', (e) => {
      if (!this.editing || e.altKey || e.ctrlKey || e.metaKey || !this.moveByKey(a.id, e.key)) return;
      e.preventDefault();
      toggle.focus();
    });
    head.addEventListener('pointerdown', (e) => {
      dragged = false;
      if (!this.editing || e.button !== 0 || (e.target as Element).closest('.vdd-area-hide')) return;
      this.drag(e, a, box, () => (dragged = true));
    });
  }

  /** ←/→ changes the edge, ↑/↓ the order. */
  private moveByKey(id: string, key: string): boolean {
    const dock = this.dockOf(id);
    if (key === 'ArrowLeft' || key === 'ArrowRight') {
      const to = DOCKS[DOCKS.indexOf(dock) + (key === 'ArrowLeft' ? -1 : 1)];
      if (to) place(this.layout, id, to, this.layout.docks[to].length);
    } else if (key === 'ArrowUp' || key === 'ArrowDown') {
      // Past the next visible area; hidden ones keep their place.
      const shown = this.shown(dock);
      const other = shown[shown.indexOf(id) + (key === 'ArrowUp' ? -1 : 1)];
      if (other) {
        const at = this.layout.docks[dock].indexOf(other);
        place(this.layout, id, dock, at);
      }
    } else return false;
    this.commit();
    return true;
  }

  private drag(start: PointerEvent, a: Area, box: HTMLElement, started: () => void): void {
    let ghost: HTMLElement | null = null;
    let target: { dock: Dock; before: string | null } | null = null;
    const mark = h('div', { class: 'vdd-drop-mark' });
    track(
      start,
      (e) => {
        if (!ghost) {
          if (Math.hypot(e.clientX - start.clientX, e.clientY - start.clientY) < 5) return;
          started();
          ghost = h('div', { class: 'vdd-area-ghost' }, a.title);
          document.body.append(ghost);
          box.classList.add('vdd-dragged');
        }
        ghost.style.left = `${e.clientX + 10}px`;
        ghost.style.top = `${e.clientY + 8}px`;
        mark.remove();
        target = null;
        for (const { dock, dom } of this.built) {
          const r = dom.getBoundingClientRect();
          const over = !target && e.clientX >= r.left - 30 && e.clientX <= r.right + 30 && e.clientY >= r.top - 30 && e.clientY <= r.bottom + 30;
          dom.classList.toggle('vdd-drop', over);
          if (!over) continue;
          const others = Array.from(dom.querySelectorAll<HTMLElement>('.vdd-area')).filter((x) => x !== box);
          const next = others.find((x) => {
            const b = x.getBoundingClientRect();
            return dock === 'bottom' ? e.clientX < b.left + b.width / 2 : e.clientY < b.top + b.height / 2;
          });
          target = { dock, before: next?.dataset.area ?? null };
          const stack = dom.querySelector('.vdd-dock-stack')!;
          stack.insertBefore(mark, next ?? null);
        }
      },
      (e) => {
        if (!ghost) return;
        ghost.remove();
        mark.remove();
        box.classList.remove('vdd-dragged');
        if (target && e.type === 'pointerup') {
          const rest = this.layout.docks[target.dock].filter((x) => x !== a.id);
          place(this.layout, a.id, target.dock, target.before ? rest.indexOf(target.before) : rest.length);
        }
        // After the click event that follows the drop.
        setTimeout(() => this.commit(), 0);
      },
    );
  }

  // --------------------------------------------------------------- sizes

  /** Largest size of a dock, so that the text keeps some room. */
  private limit(dock: Dock): number {
    return Math.max(MIN_SIZE[dock], dock === 'bottom' ? window.innerHeight * 0.6 : window.innerWidth * 0.4);
  }

  /** Bar at the inner edge of a dock that changes its size (layout mode). */
  private edge(dock: Dock): HTMLElement {
    const { t } = this.ctx;
    const e = h('div', { class: 'vdd-dock-edge', role: 'separator', tabindex: '0', 'aria-label': t('Size of the area', 'Größe des Bereichs'), 'aria-orientation': dock === 'bottom' ? 'horizontal' : 'vertical' });
    const set = (v: number) => {
      this.layout.size[dock] = Math.round(Math.max(MIN_SIZE[dock], Math.min(v, this.limit(dock))));
      this.position();
    };
    const save = () => this.ctx.save(clone(this.layout));
    e.addEventListener('pointerdown', (d) => {
      if (d.button !== 0) return;
      d.preventDefault();
      const old = Math.min(this.layout.size[dock], this.limit(dock));
      track(d, (m) => set(old + (dock === 'left' ? m.clientX - d.clientX : dock === 'right' ? d.clientX - m.clientX : d.clientY - m.clientY)), save);
    });
    e.addEventListener('keydown', (k) => {
      const grow = { left: 'ArrowRight', right: 'ArrowLeft', bottom: 'ArrowUp' }[dock];
      const shrink = { left: 'ArrowLeft', right: 'ArrowRight', bottom: 'ArrowDown' }[dock];
      if (k.key !== grow && k.key !== shrink) return;
      k.preventDefault();
      set(this.layout.size[dock] + (k.key === grow ? 16 : -16));
      save();
    });
    return e;
  }

  /** Bar between two open areas of a dock. */
  private divider(a: string, b: string, dock: Dock): HTMLElement {
    const e = h('div', { class: 'vdd-area-divider' });
    e.addEventListener('pointerdown', (d) => {
      if (d.button !== 0) return;
      d.preventDefault();
      const [x, y] = [this.boxes.get(a)!.box, this.boxes.get(b)!.box];
      const length = (n: HTMLElement) => (dock === 'bottom' ? n.offsetWidth : n.offsetHeight);
      const [lx, ly] = [length(x), length(y)];
      const weights = this.weight(a) + this.weight(b);
      track(
        d,
        (m) => {
          const delta = dock === 'bottom' ? m.clientX - d.clientX : m.clientY - d.clientY;
          const size = Math.max(60, Math.min(lx + ly - 60, lx + delta));
          this.layout.weight[a] = (weights * size) / (lx + ly);
          this.layout.weight[b] = weights - this.layout.weight[a];
          x.style.flexGrow = String(this.layout.weight[a]);
          y.style.flexGrow = String(this.layout.weight[b]);
        },
        () => this.ctx.save(clone(this.layout)),
      );
    });
    return e;
  }

  private weight(id: string): number {
    return this.layout.weight[id] ?? 1;
  }

  // -------------------------------------------------------------- drawing

  /** Rebuilds the docks; the areas themselves are kept (search text, scroll position). */
  render(): void {
    const { t } = this.ctx;
    const focus = document.activeElement as HTMLElement | null;
    const scroll = Array.from(document.querySelectorAll<HTMLElement>('.vdd-dock *')).filter((e) => e.scrollTop).map((e) => [e, e.scrollTop] as const);

    this.strips = this.narrow();
    if (this.open && !this.strips.has(this.open)) this.open = null;
    document.querySelectorAll('.vdd-dock, .vdd-dock-strip').forEach((e) => e.remove());
    this.built = [];
    for (const dock of DOCKS) {
      const ids = this.shown(dock);
      if (!ids.length && !this.editing) continue;
      if (this.strips.has(dock)) {
        document.body.append(this.strip(dock, ids));
        if (this.open !== dock) continue;
      }
      const stack = h('div', { class: 'vdd-dock-stack' });
      ids.forEach((id, i) => {
        const { box, toggle } = this.boxes.get(id)!;
        const closed = this.layout.collapsed.includes(id);
        box.classList.toggle('vdd-area-closed', closed);
        box.style.flexGrow = closed ? '0' : String(this.weight(id));
        toggle.setAttribute('aria-expanded', String(!closed));
        toggle.querySelector('.vdd-area-mark')!.textContent = closed ? '▸' : '▾';
        const last = ids[i - 1];
        if (this.editing && last && !closed && !this.layout.collapsed.includes(last)) stack.append(this.divider(last, id, dock));
        stack.append(box);
      });
      const dom = h('aside', { class: `vdd-dock vdd-dock-${dock}${this.strips.has(dock) ? ' vdd-dock-over' : ''}${ids.length ? '' : ' vdd-dock-empty'}`, 'data-dock': dock });
      if (ids.some((id) => this.area(id).info)) {
        const where = h('button', { type: 'button', class: 'vdd-dock-where', title: t('Scroll to this fragment', 'Zu diesem Fragment scrollen') });
        where.addEventListener('click', () => this.ctx.showCurrent());
        this.fillWhere(where);
        dom.append(where);
      }
      dom.append(stack);
      if (!ids.length) stack.append(h('span', { class: 'vdd-dock-hint' }, t('Drag here', 'Hierher ziehen')));
      if (this.editing && ids.length) dom.append(this.edge(dock));
      document.body.append(dom);
      this.built.push({ dock, dom });
    }
    this.hiddenList.textContent = '';
    for (const id of this.layout.hidden) {
      const b = h('button', { type: 'button' }, `+ ${this.area(id).title}`);
      b.title = t('Show again', 'Wieder einblenden');
      b.addEventListener('click', () => {
        this.layout.hidden = toggled(this.layout.hidden, id, false);
        this.commit();
      });
      this.hiddenList.append(b);
    }
    this.position();
    for (const [e, top] of scroll) e.scrollTop = top;
    if (focus && focus !== document.activeElement && focus.isConnected && focus.closest('.vdd-dock')) focus.focus({ preventScroll: true });
    this.ctx.changed();
  }

  /** Side docks to fold so that the text stays readable: the left one first. */
  private narrow(): Set<Dock> {
    const out = new Set<Dock>();
    if (this.editing) return out;
    const width = (d: Dock) => (out.has(d) ? STRIP : this.shown(d).length ? Math.min(this.layout.size[d], this.limit(d)) : 0);
    for (const d of ['left', 'right'] as const) {
      if (this.shown(d).length && window.innerWidth - width('left') - width('right') < MIN_TEXT) out.add(d);
    }
    return out;
  }

  private strip(dock: Dock, ids: string[]): HTMLElement {
    const s = h('div', { class: `vdd-dock-strip vdd-dock-strip-${dock}` });
    for (const id of ids) {
      const b = h('button', { type: 'button', 'aria-expanded': String(this.open === dock) }, this.area(id).title, this.badge(id));
      b.addEventListener('click', () => {
        if (this.open === dock) this.closeStrip();
        else this.reveal(id);
      });
      s.append(b);
    }
    return s;
  }

  /** Room of the docks around the text, as CSS variables of the page. */
  private position(): void {
    const root = document.documentElement.style;
    for (const d of DOCKS) {
      const any = this.shown(d).length > 0;
      const full = Math.min(this.layout.size[d], this.limit(d));
      const room = this.strips.has(d) ? STRIP : any ? full : this.editing ? 72 : 0;
      root.setProperty(`--vdd-room-${d}`, `${room}px`);
      root.setProperty(`--vdd-dock-${d}`, `${any ? Math.min(full, window.innerWidth - STRIP * 2) : room}px`);
    }
  }

  /** Height the bottom dock covers. */
  get bottom(): number {
    return this.shown('bottom').length ? Math.min(this.layout.size.bottom, this.limit('bottom')) : 0;
  }
}

/** Follows a pointer until it is released. */
function track(start: PointerEvent, move: (e: PointerEvent) => void, end: (e: PointerEvent) => void): void {
  const mine = (e: PointerEvent) => e.pointerId === start.pointerId;
  const onMove = (e: PointerEvent) => {
    if (mine(e)) move(e);
  };
  const onEnd = (e: PointerEvent) => {
    if (!mine(e)) return;
    window.removeEventListener('pointermove', onMove);
    window.removeEventListener('pointerup', onEnd);
    window.removeEventListener('pointercancel', onEnd);
    end(e);
  };
  window.addEventListener('pointermove', onMove);
  window.addEventListener('pointerup', onEnd);
  window.addEventListener('pointercancel', onEnd);
}
