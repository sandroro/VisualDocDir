// Dialog to choose a link target across all documents (REF-003, REF-012).

import { h, modal } from './dialog';
import * as rpc from './rpc';
import { FragmentRef, fragmentSearch } from './search';
import { emptyFilter, filterBar } from './trace';

export type { FragmentRef } from './search';

export interface Pick {
  target: FragmentRef;
  rel: string | null;
}

/** Relation types offered first; others can be typed. */
const RELATIONS = ['see', 'refine', 'implement', 'verify', 'test', 'use', 'apply', 'describe'];

export function pickTarget(t: (en: string, de: string) => string, initial = ''): Promise<Pick | null> {
  return new Promise((resolve) => {
    modal((close) => {
      const finish = (p: Pick | null) => {
        close();
        resolve(p);
      };
      const rel = h('input', { type: 'text', list: 'vdd-rels', placeholder: t('relation (optional)', 'Relation (optional)') });
      const list = h('datalist', { id: 'vdd-rels' }, ...RELATIONS.map((r) => h('option', { value: r })));
      // DocDir types and the types used in the project (REF-004).
      rpc
        .call<string[]>('vdd/relationTypes', {})
        .then((types) => list.replaceChildren(...types.map((r) => h('option', { value: r }))))
        .catch(() => {});
      const filter = emptyFilter();
      const search = fragmentSearch({
        t,
        searchFilter: () => filter,
        placeholder: t('Name, alias, URN or filter (kind:table, doc:…)', 'Name, Alias, URN oder Filter (kind:tabelle, doc:…)'),
        initial,
        onPick: (r) => finish({ target: r, rel: rel.value.trim() || null }),
        onEscape: () => finish(null),
      });
      const cancel = h('button', {}, t('Cancel', 'Abbrechen'));
      cancel.addEventListener('click', () => finish(null));
      if (initial) search.run();
      // Filters by type, kind, document and view (REF-012).
      const bar = h('div', {});
      void filterBar({ t }, filter, () => search.run(), { rels: false }).then((b) => bar.append(b));
      return h(
        'div',
        { class: 'vdd-picker' },
        h('h2', {}, t('Insert link', 'Link einfügen')),
        h('div', { class: 'vdd-row' }, search.input, rel, list),
        bar,
        search.results,
        h('div', { class: 'vdd-buttons' }, cancel),
      );
    });
  });
}
