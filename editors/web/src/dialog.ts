// Small modal dialogs, menus and notifications inside the webview.

export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs: Record<string, string> = {},
  ...children: (Node | string | null | undefined | false)[]
): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === 'class') e.className = v;
    else e.setAttribute(k, v);
  }
  for (const c of children) if (c) e.append(c);
  return e;
}

/** Lists, tables and graphs that scroll themselves, below fixed filters. */
const SCROLLERS = '.vdd-graph-area, .vdd-matrix-area, .vdd-grid-wrap, .vdd-results, .vdd-compare-refs';

/**
 * Exactly one part of a dialog scrolls, title and buttons stay visible
 * (EDT-020): its list, table or graph, otherwise all between title and buttons.
 */
function fixFrame(card: HTMLElement): void {
  const parts = Array.from(card.children);
  const buttons = parts.find((e) => e.classList.contains('vdd-buttons'));
  if (!buttons) return; // own frame, e.g. the meta data dialog
  const own = parts.find((e) => e.matches(SCROLLERS));
  if (own) {
    own.classList.add('vdd-dialog-scroll');
    return;
  }
  const body = h('div', { class: 'vdd-dialog-scroll vdd-dialog-body' });
  body.append(...parts.slice(0, parts.indexOf(buttons)).filter((e) => e.tagName !== 'H2'));
  buttons.before(body);
}

/** Shows a modal; `build` receives a close function. */
export function modal(build: (close: () => void) => HTMLElement): () => void {
  const overlay = h('div', { class: 'vdd-overlay' });
  const close = () => overlay.remove();
  const card = build(close);
  card.classList.add('vdd-dialog');
  fixFrame(card);
  overlay.append(card);
  overlay.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') close();
  });
  document.body.append(overlay);
  (card.querySelector('input, select, button') as HTMLElement | null)?.focus();
  return close;
}

/** Asks for a line of text; null if cancelled. */
export function prompt(title: string, label: string, value = '', ok = 'OK', cancel = 'Cancel'): Promise<string | null> {
  return new Promise((resolve) => {
    modal((close) => {
      const input = h('input', { type: 'text', value });
      const done = (v: string | null) => {
        close();
        resolve(v);
      };
      input.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') done(input.value);
        if (e.key === 'Escape') done(null);
      });
      const okBtn = h('button', { class: 'vdd-primary' }, ok);
      okBtn.addEventListener('click', () => done(input.value));
      const cancelBtn = h('button', {}, cancel);
      cancelBtn.addEventListener('click', () => done(null));
      setTimeout(() => input.select(), 0);
      return h('div', {}, h('h2', {}, title), h('label', {}, label, input), h('div', { class: 'vdd-buttons' }, cancelBtn, okBtn));
    });
  });
}

export function confirm(title: string, text: string, ok: string, cancel: string): Promise<boolean> {
  return new Promise((resolve) => {
    modal((close) => {
      const done = (v: boolean) => {
        close();
        resolve(v);
      };
      const okBtn = h('button', { class: 'vdd-primary vdd-danger' }, ok);
      okBtn.addEventListener('click', () => done(true));
      const cancelBtn = h('button', {}, cancel);
      cancelBtn.addEventListener('click', () => done(false));
      // Line breaks in the text are kept (e.g. lists of renames).
      return h('div', {}, h('h2', {}, title), h('p', { class: 'vdd-confirm-text' }, text), h('div', { class: 'vdd-buttons' }, cancelBtn, okBtn));
    });
  });
}

export interface MenuItem {
  label: string;
  /** Shortcut or file name, right-aligned. */
  hint?: string;
  /** Longer explanation as tooltip. */
  tip?: string;
  danger?: boolean;
  /** Shown but not selectable; `tip` says why. */
  disabled?: boolean;
  run: () => void;
  /** Opens a submenu instead of running. */
  submenu?: () => (MenuItem | null)[];
}

/** Removes all open menus (or those from `level` on). */
function closeMenus(level = 0): void {
  document.querySelectorAll<HTMLElement>('.vdd-menu').forEach((m) => {
    if (Number(m.dataset.level ?? 0) >= level) m.remove();
  });
  if (level === 0) document.removeEventListener('mousedown', away);
}

function away(e: Event): void {
  if (!(e.target as Element).closest?.('.vdd-menu')) closeMenus();
}

/**
 * Menu lists use `null` both for a separator and for an entry that does not
 * apply: separators only between groups – never doubled, first or last.
 */
export function menuEntries(items: (MenuItem | null)[]): (MenuItem | null)[] {
  const out: (MenuItem | null)[] = [];
  for (const it of items) {
    if (it || (out.length && out[out.length - 1])) out.push(it);
  }
  while (out.length && !out[out.length - 1]) out.pop();
  return out;
}

/**
 * Context menu below `anchor`. Entries with a submenu open it beside the
 * entry (click, hover or →); the parent menu stays open.
 */
export function menu(anchor: HTMLElement, items: (MenuItem | null)[], level = 0): HTMLElement {
  closeMenus(level);
  const m = h('div', { class: level ? 'vdd-menu vdd-submenu' : 'vdd-menu', role: 'menu' });
  m.dataset.level = String(level);
  let hoverTimer: ReturnType<typeof setTimeout> | undefined;
  const entries = menuEntries(items);
  if (!entries.length) m.append(h('div', { class: 'vdd-menu-empty' }, document.documentElement.lang === 'de' ? 'Keine Einträge' : 'No entries'));
  for (const it of entries) {
    if (!it) {
      m.append(h('hr', { role: 'separator' }));
      continue;
    }
    const label = h('span', { class: 'vdd-menu-label' }, it.label);
    const b = h('button', { class: it.danger ? 'vdd-danger' : '', role: 'menuitem' }, label, it.hint ? h('span', { class: 'vdd-hint' }, it.hint) : null);
    if (it.tip) b.title = it.tip;
    // Not the attribute `disabled`: the entry keeps focus and tooltip.
    if (it.disabled) b.setAttribute('aria-disabled', 'true');
    // One highlighted entry: the pointer takes the keyboard focus along.
    b.addEventListener('mouseenter', () => b.focus({ preventScroll: true }));
    const open = () => {
      m.querySelectorAll('.vdd-open').forEach((x) => x.classList.remove('vdd-open'));
      b.classList.add('vdd-open');
      return menu(b, it.submenu!(), level + 1);
    };
    if (it.submenu) {
      b.setAttribute('aria-haspopup', 'menu');
      b.append(h('span', { class: 'vdd-submenu-mark' }, '▸'));
      b.addEventListener('mouseenter', () => {
        clearTimeout(hoverTimer);
        hoverTimer = setTimeout(open, 150);
      });
      b.addEventListener('mouseleave', () => clearTimeout(hoverTimer));
      b.addEventListener('keydown', (e) => {
        if (e.key === 'ArrowRight' || e.key === 'Enter') {
          e.preventDefault();
          (open().querySelector('button') as HTMLElement | null)?.focus();
        }
      });
    } else {
      // Hovering a plain entry closes a submenu opened by a sibling.
      b.addEventListener('mouseenter', () => {
        clearTimeout(hoverTimer);
        hoverTimer = setTimeout(() => {
          m.querySelectorAll('.vdd-open').forEach((x) => x.classList.remove('vdd-open'));
          closeMenus(level + 1);
        }, 150);
      });
    }
    b.addEventListener('click', (e) => {
      e.stopPropagation();
      clearTimeout(hoverTimer);
      if (it.disabled) return;
      if (it.submenu) {
        open();
        return;
      }
      closeMenus();
      it.run();
    });
    m.append(b);
  }
  document.body.append(m);
  const r = anchor.getBoundingClientRect();
  if (level === 0) {
    m.style.left = `${r.left + window.scrollX}px`;
    m.style.top = `${r.bottom + window.scrollY + 2}px`;
  } else {
    // Beside the entry; to the left if there is no room on the right.
    const width = m.getBoundingClientRect().width;
    const right = r.right + width > window.innerWidth && r.left - width > 0;
    m.style.left = `${(right ? r.left - width : r.right) + window.scrollX}px`;
    m.style.top = `${r.top + window.scrollY - 4}px`;
  }
  if (level === 0) {
    (m.querySelector('button') as HTMLElement | null)?.focus();
    setTimeout(() => document.addEventListener('mousedown', away), 0);
  }
  m.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      closeMenus(level);
      (anchor as HTMLElement).focus();
    } else if (e.key === 'ArrowLeft' && level > 0) {
      e.preventDefault();
      closeMenus(level);
      anchor.classList.remove('vdd-open');
      anchor.focus();
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const buttons = Array.from(m.querySelectorAll<HTMLElement>(':scope > button'));
      const i = buttons.indexOf(document.activeElement as HTMLElement);
      buttons[(i + (e.key === 'ArrowDown' ? 1 : buttons.length - 1)) % buttons.length]?.focus();
    }
  });
  return m;
}

/** Short message at the bottom of the window, optionally with an action. */
export function toast(text: string, error = false, action?: { label: string; run: () => void }): void {
  document.querySelectorAll('.vdd-toast').forEach((e) => e.remove());
  const t = h('div', { class: error ? 'vdd-toast vdd-toast-error' : 'vdd-toast' }, text);
  if (action) {
    const b = h('button', { class: 'vdd-toast-action' }, action.label);
    b.addEventListener('click', () => {
      t.remove();
      action.run();
    });
    t.append(b);
  }
  document.body.append(t);
  setTimeout(() => t.remove(), error || action ? 8000 : 3000);
}
