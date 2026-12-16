// Fragment search over all documents (REF-012), shared by the link picker,
// the delete dialog and the navigation pane.

import { h } from './dialog';
import * as rpc from './rpc';

export interface FragmentRef {
  urn: string | null;
  name: string;
  aliasPath: string;
  kind: string;
  dir: string;
}

export interface SearchOptions {
  t: (en: string, de: string) => string;
  placeholder: string;
  /** Called with the chosen fragment (click or Enter). */
  onPick: (r: FragmentRef) => void;
  /** Drops or reorders results before display. */
  filter?: (found: FragmentRef[]) => FragmentRef[];
  /** Extra hint per result, e.g. the document. */
  hint?: (r: FragmentRef) => string;
  onEscape?: () => void;
  limit?: number;
  /** Element filters sent with the query (REF-012). */
  searchFilter?: () => unknown;
  initial?: string;
}

export interface Search {
  input: HTMLInputElement;
  results: HTMLElement;
  /** Clears field and results. */
  clear(): void;
  /** Runs the query now (e.g. for an initial value). */
  run(): void;
}

/** A search field with a result list; arrows choose, Enter picks. */
export function fragmentSearch(o: SearchOptions): Search {
  const input = h('input', { type: 'search', placeholder: o.placeholder });
  input.value = o.initial ?? '';
  const results = h('div', { class: 'vdd-results', role: 'listbox' });
  let found: FragmentRef[] = [];
  let active = 0;
  let seq = 0;

  const show = () => {
    results.textContent = '';
    found.forEach((r, i) => {
      const extra = o.hint?.(r);
      const b = h(
        'button',
        { class: i === active ? 'vdd-result vdd-active' : 'vdd-result', role: 'option', title: r.aliasPath },
        r.name,
        h('span', { class: 'vdd-hint' }, extra ? `${extra} · ${r.aliasPath}` : r.aliasPath),
      );
      b.addEventListener('mousedown', (e) => e.preventDefault());
      b.addEventListener('click', () => o.onPick(r));
      results.append(b);
    });
    if (!found.length && input.value.trim()) results.append(h('div', { class: 'vdd-hint' }, o.t('No matches', 'Keine Treffer')));
  };

  const query = async () => {
    const q = input.value.trim();
    const mine = ++seq;
    const all = q ? await rpc.call<FragmentRef[]>('vdd/searchFragments', { query: q, filter: o.searchFilter?.() ?? null }) : [];
    if (mine !== seq) return; // a newer query is running
    const kept = all.filter((r) => r.urn);
    found = (o.filter ? o.filter(kept) : kept).slice(0, o.limit ?? 15);
    active = 0;
    show();
  };

  let timer: ReturnType<typeof setTimeout> | undefined;
  input.addEventListener('input', () => {
    clearTimeout(timer);
    timer = setTimeout(() => void query(), 150);
  });
  input.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown') active = Math.min(active + 1, found.length - 1);
    else if (e.key === 'ArrowUp') active = Math.max(active - 1, 0);
    else if (e.key === 'Enter') {
      e.preventDefault();
      if (found[active]) o.onPick(found[active]);
      return;
    } else if (e.key === 'Escape' && o.onEscape) {
      e.preventDefault();
      e.stopPropagation();
      o.onEscape();
      return;
    } else return;
    e.preventDefault();
    show();
    results.children[active]?.scrollIntoView?.({ block: 'nearest' });
  });

  return {
    input,
    results,
    clear() {
      input.value = '';
      found = [];
      seq++;
      show();
    },
    run: () => void query(),
  };
}
