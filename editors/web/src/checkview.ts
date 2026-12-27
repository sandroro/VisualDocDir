// Overview of the problems of the document or of all documents (CHK-006),
// with a jump to the element, where the hint offers the repair. The language
// server checks (`vdd/problems`), as for its diagnostics.
//
// dd:urn:uuid:2e6fd049-1f9c-4d4a-9e5e-46ccfdb6ca9d?rel=implement

import { h, modal } from './dialog';
import type { Ctx } from './features';
import * as rpc from './rpc';

type Severity = 'error' | 'warning' | 'info';

interface Problem {
  severity: Severity;
  code: string;
  message: string;
  urn: string | null;
  name: string;
  aliasPath: string;
  document: string;
  dir: string;
  file: string | null;
  line: number | null;
}

const SEVERITIES: [Severity, string, string][] = [
  ['error', 'Errors', 'Fehler'],
  ['warning', 'Warnings', 'Warnungen'],
  ['info', 'Hints', 'Hinweise'],
];

export function openCheck(ctx: Ctx): void {
  const { t } = ctx;
  modal((close) => {
    let scope: 'dir' | 'all' = 'dir';
    let problems: Problem[] = [];
    const hidden = new Set<Severity>();
    let run = 0;
    const filters = h('div', { class: 'vdd-row vdd-check-filters' });
    const list = h('div', { class: 'vdd-grid-wrap vdd-check-list', 'aria-live': 'polite' });

    const draw = () => {
      filters.replaceChildren(
        ...SEVERITIES.map(([s, en, de]) => {
          const n = problems.filter((p) => p.severity === s).length;
          const box = h('input', { type: 'checkbox', 'data-severity': s });
          box.checked = !hidden.has(s);
          box.addEventListener('change', () => {
            if (box.checked) hidden.delete(s);
            else hidden.add(s);
            draw();
          });
          return h('label', {}, box, ` ${t(en, de)} (${n})`);
        }),
      );
      const shown = problems.filter((p) => !hidden.has(p.severity));
      list.replaceChildren();
      if (!shown.length) list.append(h('p', { class: 'vdd-hint' }, problems.length ? t('Everything is hidden.', 'Alles ist ausgeblendet.') : t('No problems found.', 'Keine Probleme gefunden.')));
      let document = '';
      let dir = '';
      for (const p of shown) {
        if (scope === 'all' && p.document !== document) list.append(h('h3', {}, p.document));
        if (p.dir !== dir || p.document !== document) list.append(h('div', { class: 'vdd-check-element', title: p.aliasPath }, p.name));
        ({ document, dir } = p);
        const place = p.line ? `${p.file}:${p.line}` : '';
        const entry = h('button', { class: `vdd-result vdd-check-entry vdd-check-${p.severity}`, title: p.code }, p.message, h('span', { class: 'vdd-hint' }, place));
        entry.addEventListener('click', () => {
          close();
          const i = ctx.model().fragments.findIndex((f) => f.dir === p.dir);
          if (i >= 0) ctx.jump(i);
          else ctx.openFragment(p.dir);
        });
        list.append(entry);
      }
    };

    const load = async () => {
      const mine = ++run;
      list.replaceChildren(h('p', { class: 'vdd-hint' }, t('Checking…', 'Wird geprüft…')));
      try {
        ctx.flush();
        const found = await rpc.call<Problem[]>('vdd/problems', { dir: ctx.model().dir, scope });
        if (mine !== run) return;
        problems = found;
        draw();
      } catch (e) {
        if (mine === run) list.replaceChildren(h('p', { class: 'vdd-error' }, (e as Error).message));
      }
    };

    const all = h('input', { type: 'checkbox', class: 'vdd-check-all' });
    all.addEventListener('change', () => {
      scope = all.checked ? 'all' : 'dir';
      void load();
    });
    const done = h('button', {}, t('Close', 'Schließen'));
    done.addEventListener('click', close);
    void load();
    return h(
      'div',
      { class: 'vdd-list-view vdd-check' },
      h('h2', {}, t('Check document', 'Dokument prüfen')),
      h('label', { class: 'vdd-row' }, all, t('All documents', 'Alle Dokumente')),
      filters,
      list,
      h('div', { class: 'vdd-buttons' }, done),
    );
  });
}
