// Swapping numbered IDs (STR-016). DocDir sorts these fragments by name,
// so "move up/down" swaps the two IDs. A preview is required before: the
// links to both fragments (they stay valid, their visible ID changes) and
// the plain-text mentions of the IDs, each of which can be left out.
//
// dd:urn:uuid:fbe1ec71-ae1f-4026-b346-91a61d0855bd?rel=implement

import { h, modal, toast } from './dialog';
import * as rpc from './rpc';
import type { FragmentRef } from './search';
import type { Context, ImpactItem, Plan } from './structure';

export interface Mention {
  path: string;
  byte: number;
  old: string;
  new: string;
  line: number;
  text: string;
  /** Column of the ID in `text` (characters). */
  col: number;
  place: string;
  aliasPath: string | null;
}

export interface SwapImpact {
  a: FragmentRef;
  b: FragmentRef;
  idA: string;
  idB: string;
  links: ImpactItem[];
  mentions: Mention[];
  labels: number;
}

type T = Context['t'];

/** The line of a mention with the ID marked as old → new. */
function mentionLine(m: Mention): HTMLElement {
  const chars = Array.from(m.text);
  const at = chars.slice(m.col, m.col + Array.from(m.old).length).join('') === m.old ? m.col : chars.join('').indexOf(m.old);
  if (at < 0) return h('code', {}, m.text.trim());
  const before = chars.slice(0, at).join('');
  const after = chars.slice(at + Array.from(m.old).length).join('');
  return h('code', {}, before.trimStart(), h('del', {}, m.old), h('ins', {}, m.new), after.trimEnd());
}

/** Shows the preview; resolves with the chosen mentions or null (cancelled). */
export function swapDialog(t: T, impact: SwapImpact): Promise<Mention[] | null> {
  return new Promise((resolve) => {
    modal((close) => {
      const done = (r: Mention[] | null) => {
        close();
        resolve(r);
      };
      const body = h('div', { class: 'vdd-swap' });
      body.append(
        h('p', {}, t(`“${impact.a.name}” gets ${impact.idB}, “${impact.b.name}” gets ${impact.idA}.`, `„${impact.a.name}“ bekommt ${impact.idB}, „${impact.b.name}“ bekommt ${impact.idA}.`)),
        h(
          'p',
          { class: 'vdd-hint' },
          t(
            'Contents, URNs and links stay; links from other documents and source code keep their target. What changes is the visible ID: link labels, PDF margin, lists.',
            'Inhalte, URNs und Links bleiben; Links aus anderen Dokumenten und aus Quellcode zeigen weiter auf dasselbe Element. Es ändert sich die sichtbare ID: Linkbeschriftung, PDF-Rand, Listen.',
          ),
        ),
      );

      // Links (information only).
      body.append(h('h3', {}, t(`Links to both (${impact.links.length})`, `Links auf beide (${impact.links.length})`)));
      if (impact.links.length) {
        const groups = new Map<string, ImpactItem[]>();
        for (const l of impact.links) groups.set(l.from.aliasPath, [...(groups.get(l.from.aliasPath) ?? []), l]);
        const list = h('div', { class: 'vdd-impact' });
        for (const [path, ls] of groups) {
          list.append(h('div', { class: 'vdd-impact-source' }, ls[0].from.name, h('span', { class: 'vdd-hint' }, path)));
          for (const l of ls) list.append(h('div', { class: 'vdd-impact-row vdd-swap-link' }, `${l.rel ?? t('link', 'Link')} → ${l.to.name}`));
        }
        body.append(list);
      } else body.append(h('p', { class: 'vdd-hint' }, t('none', 'keine')));

      // Mentions: each can be left out.
      body.append(h('h3', {}, t(`Mentions in plain text (${impact.mentions.length})`, `Erwähnungen im Klartext (${impact.mentions.length})`)));
      const boxes: HTMLInputElement[] = [];
      if (impact.mentions.length) {
        const all = h('input', { type: 'checkbox', class: 'vdd-swap-all' });
        all.checked = true;
        all.addEventListener('change', () => boxes.forEach((b) => (b.checked = all.checked)));
        body.append(h('label', { class: 'vdd-meta-check' }, all, t('change all', 'alle ändern')));
        const list = h('div', { class: 'vdd-swap-mentions' });
        for (const m of impact.mentions) {
          const box = h('input', { type: 'checkbox', class: 'vdd-swap-mention' });
          box.checked = true;
          boxes.push(box);
          const file = m.path.split(/[\\/]/).pop() ?? '';
          list.append(h('label', { class: 'vdd-swap-row' }, box, h('span', { class: 'vdd-swap-place' }, m.aliasPath ?? m.place, h('span', { class: 'vdd-hint' }, ` ${file}:${m.line}`)), mentionLine(m)));
        }
        body.append(list);
      } else body.append(h('p', { class: 'vdd-hint' }, t('none', 'keine')));
      if (impact.labels) {
        body.append(
          h('p', { class: 'vdd-hint' }, t(`${impact.labels} reference labels ([][…]) stay: they only name the link inside the text.`, `${impact.labels} Referenzlabels ([][…]) bleiben: Sie benennen den Link nur im Text.`)),
        );
      }
      body.append(h('p', { class: 'vdd-hint' }, t('Documents not loaded here (other collections) are not checked.', 'Nicht geladene Dokumente (andere Collections) werden nicht geprüft.')));

      const ok = h('button', { type: 'button', class: 'vdd-primary' }, t('Swap', 'Tauschen'));
      ok.addEventListener('click', () => done(impact.mentions.filter((_, i) => boxes[i].checked)));
      const cancel = h('button', { type: 'button' }, t('Cancel', 'Abbrechen'));
      cancel.addEventListener('click', () => done(null));
      return h('div', {}, h('h2', {}, t(`Swap IDs ${impact.idA} ↔ ${impact.idB}`, `IDs tauschen ${impact.idA} ↔ ${impact.idB}`)), body, h('div', { class: 'vdd-buttons' }, cancel, ok));
    });
  });
}

/** Swaps the IDs of two siblings after the preview (STR-016). */
export async function swapIds(ctx: Context, dir: string, other: string, run: (plan: Promise<Plan>) => Promise<void>): Promise<void> {
  ctx.flush();
  let impact: SwapImpact;
  try {
    impact = await rpc.call<SwapImpact>('vdd/swapImpact', { dir, other });
  } catch (e) {
    toast((e as Error).message, true);
    return;
  }
  const mentions = await swapDialog(ctx.t, impact);
  if (!mentions) return;
  await run(rpc.call<Plan>('vdd/planSwapIds', { dir, other, mentions }));
}
