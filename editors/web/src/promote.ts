// Tables, images and diagrams of a text become fragments of their own with
// name, caption and meta data (STR-018). The first dialog asks for caption
// and name and lists what results. If other fragments link to the text, the
// link dialog known from deleting follows: by default the links stay on the
// text, the parent of the new fragments. Nothing changes before the last
// step; cancelling any dialog cancels the whole operation.
//
// dd:117c68c7-47e2-4cce-9940-0bfcae738f29?rel=implement

import { h, modal, toast } from './dialog';
import { parse } from './markdown';
import * as rpc from './rpc';
import type { FragmentRef } from './search';
import { Context, ImpactItem, linkDialog, Plan, run } from './structure';
import type { DocFragment } from './types';

/** Markdown before the object, the object and the Markdown after it. */
export interface Parts {
  before: string;
  object: string;
  after: string;
}

type Kind = 'table' | 'image' | 'diagram';
type Format = 'csv' | 'markdown';
type Loss = 'alignment' | 'footnotes' | 'attributes' | 'title';

export interface PromoteInfo {
  kind: Kind;
  file: string;
  caption: string;
  formats: Format[];
  csvLosses: Loss[];
  losses: Loss[];
  inPlace: boolean;
  container: boolean;
  rest: boolean;
  target: FragmentRef;
  links: ImpactItem[];
}

interface Options {
  caption: string;
  alias?: string;
  format?: Format;
}

type T = Context['t'];

const DIAGRAM = /^ {0,3}(?:`{3,}|~{3,})[ \t]*(?:\{[^}\n]*[.=\s])?\.?(?:plantuml|puml|dot|graphviz|ditaa|pikchr)(?=[\s}]|$)/i;
const IMAGE = /^!\[[\s\S]*\](?:\([\s\S]*\)|\[[^\]]*\])?\s*(?:\{[^}]*\})?$/;
const CAPTION = /^\s*(?:table)?:\s/i;

/** Whether a Markdown block is a table, an image or a diagram. */
export function isObject(block: string): boolean {
  const s = block.trim();
  if (DIAGRAM.test(s)) return true;
  // Two images in one paragraph are no single object.
  if (IMAGE.test(s)) return (s.match(/!\[/g) ?? []).length === 1;
  const b = parse(s)[0];
  return b?.type === 'raw' && b.reason === 'table' && s.includes('\n') && !(CAPTION.test(s) && !/-{2,}/.test(s));
}

/**
 * Index of the object in the blocks of a text: the block with the cursor,
 * the table a caption at the cursor belongs to, or the only object. -1 if
 * none or not clear.
 */
export function objectAt(blocks: string[], cursor: number): number {
  const at = (i: number) => i >= 0 && i < blocks.length && isObject(blocks[i]);
  if (at(cursor)) return cursor;
  if (CAPTION.test(blocks[cursor] ?? '')) {
    if (at(cursor - 1)) return cursor - 1;
    if (at(cursor + 1)) return cursor + 1;
  }
  const all = blocks.map((_, i) => i).filter(at);
  return all.length === 1 ? all[0] : -1;
}

const LOSS: Record<Loss, [string, string]> = {
  alignment: ['column alignment', 'Spaltenausrichtung'],
  footnotes: ['footnotes', 'Fußnoten'],
  attributes: ['attributes in braces (width, ID)', 'Angaben in geschweiften Klammern (Breite, ID)'],
  title: ['image title (tooltip)', 'Bildtitel (Tooltip)'],
};

const base = (p: string) => p.split(/[\\/]/).pop() ?? p;

function kindName(t: T, kind: Kind): string {
  return { table: t('table', 'Tabelle'), image: t('image', 'Bild'), diagram: t('diagram', 'Diagramm') }[kind];
}

/** Asks for caption, name and format and shows what results; null if cancelled. */
function optionsDialog(ctx: Context, f: DocFragment, info: PromoteInfo, plan: (o: Options) => Promise<Plan>): Promise<Options | null> {
  const { t } = ctx;
  return new Promise((resolve) => {
    modal((close) => {
      const done = (o: Options | null) => {
        clearTimeout(timer);
        check++;
        close();
        resolve(o);
      };
      let timer: ReturnType<typeof setTimeout> | undefined;
      let check = 0;
      const kind = kindName(t, info.kind);
      const caption = h('input', { type: 'text', id: 'vdd-promote-caption', value: info.caption });
      const name = h('input', { type: 'text', id: 'vdd-promote-name' });
      const format = h(
        'select',
        { id: 'vdd-promote-format' },
        ...info.formats.map((x) => h('option', { value: x }, x === 'csv' ? t('CSV (table editor, text.csv)', 'CSV (Tabelleneditor, text.csv)') : t('Markdown (text.md)', 'Markdown (text.md)'))),
      );
      const options = (): Options => ({
        caption: caption.value.trim(),
        alias: name.value.trim() || undefined,
        format: info.kind === 'table' ? (format.value as Format) : undefined,
      });

      const result = h('ul', { class: 'vdd-promote-result' });
      const problem = h('p', { class: 'vdd-hint vdd-warning', role: 'alert' });
      const lost = h('p', { class: 'vdd-hint vdd-warning vdd-promote-loss' });
      let names: string[] = [];
      const render = () => {
        const figure = info.kind !== 'table' && caption.value.trim() !== '';
        const isCsv = format.value === 'csv';
        const what = info.kind === 'table' ? t('Table', 'Tabelle') : figure ? t('Figure', 'Abbildung') : info.kind === 'image' ? t('Image', 'Bild') : t('Diagram', 'Diagramm');
        const file = info.kind === 'table' ? (isCsv ? 'text.csv' : 'text.md') : info.file;
        const code = (n?: string) => (n ? h('code', {}, n) : null);
        const row = (label: string, dir: string | undefined, hint: string, child: boolean) =>
          h('li', child ? { class: 'vdd-promote-child' } : {}, h('strong', {}, label), ' ', code(dir), h('span', { class: 'vdd-hint' }, ` ${hint}`));
        const items: HTMLElement[] = [];
        if (info.inPlace) {
          items.push(row(what, base(f.dir), t(`${file}; keeps identity and links`, `${file}; behält Identität und Links`), false));
        } else {
          items.push(
            row(
              f.name,
              base(f.dir),
              info.container
                ? t('stays as the group of the new elements; keeps identity and links', 'bleibt als Klammer der neuen Elemente; behält Identität und Links')
                : t('text before; keeps identity and links', 'Text davor; behält Identität und Links'),
              false,
            ),
            row(what, names[0], t(`${file}; new`, `${file}; neu`), true),
          );
          if (info.rest) items.push(row(t('Text', 'Text'), names[1], t('text after; new', 'Text danach; neu'), true));
        }
        result.replaceChildren(...items);
        const losses = [...info.losses, ...(info.kind === 'table' && isCsv ? info.csvLosses : [])];
        const list = (l: Loss[]) => l.map((x) => t(LOSS[x][0], LOSS[x][1])).join(', ') + '.';
        // Why Markdown is preselected.
        const csv = info.kind === 'table' && !isCsv && info.formats.includes('csv') ? info.csvLosses : [];
        lost.textContent = [
          losses.length ? t('Not carried over: ', 'Geht verloren: ') + list(losses) : '',
          csv.length ? t('CSV would lose: ', 'Als CSV ginge verloren: ') + list(csv) : '',
        ].filter(Boolean).join(' ');
        lost.hidden = !lost.textContent;
        ok.textContent = info.links.length ? t(`Next: ${info.links.length} links…`, `Weiter: ${info.links.length} Links…`) : t('Convert', 'Umwandeln');
      };
      // The server names the directories and checks the name.
      const refresh = async () => {
        const mine = ++check;
        try {
          const p = await plan(options());
          if (mine !== check) return;
          names = newDirs(p, f.dir);
          problem.textContent = '';
        } catch (e) {
          if (mine !== check) return;
          problem.textContent = (e as Error).message;
        }
        problem.hidden = !problem.textContent;
        render();
      };
      const changed = () => {
        render();
        clearTimeout(timer);
        timer = setTimeout(() => void refresh(), 300);
      };
      for (const i of [caption, name]) i.addEventListener('input', changed);
      format.addEventListener('change', changed);

      const ok = h('button', { type: 'button', class: 'vdd-primary' });
      const submit = async () => {
        clearTimeout(timer);
        await refresh();
        if (problem.hidden) done(options());
        else name.focus();
      };
      ok.addEventListener('click', () => void submit());
      const cancel = h('button', { type: 'button' }, t('Cancel', 'Abbrechen'));
      cancel.addEventListener('click', () => done(null));

      const label = (id: string, text: string) => h('label', { class: 'vdd-meta-label', for: id }, text);
      const grid = h('div', { class: 'vdd-meta-grid' });
      grid.append(
        label('vdd-promote-caption', t('Caption', 'Beschriftung')),
        h(
          'div',
          {},
          caption,
          h('span', { class: 'vdd-hint' }, info.kind === 'table' ? t('listed in the list of tables', 'erscheint im Tabellenverzeichnis') : t('listed in the list of figures; empty: image without figure', 'erscheint im Abbildungsverzeichnis; leer: Bild ohne Abbildung')),
        ),
      );
      if (!info.inPlace) {
        name.placeholder = t('from the caption', 'aus der Beschriftung');
        grid.append(label('vdd-promote-name', t('Name', 'Name')), name);
      }
      if (info.formats.length > 1) grid.append(label('vdd-promote-format', t('Format', 'Format')), format);
      const card = h(
        'div',
        { class: 'vdd-new-fragment vdd-promote' },
        h('h2', {}, t(`Convert ${kind} into its own fragment`, `${kind} in eigenes Fragment umwandeln`)),
        grid,
        lost,
        h('h3', {}, t('Result', 'Was entsteht')),
        result,
        problem,
        h('div', { class: 'vdd-buttons' }, cancel, ok),
      );
      card.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && (e.target as HTMLElement).tagName === 'INPUT') {
          e.preventDefault();
          void submit();
        } else if (e.key === 'Escape') done(null);
      });
      problem.hidden = true;
      render();
      void refresh();
      setTimeout(() => caption.focus(), 0);
      return card;
    });
  });
}

/** Names of the new directories directly in `dir`, in order. */
function newDirs(plan: Plan, dir: string): string[] {
  const out = new Set<string>();
  for (const c of plan.creates) {
    const rel = c.path.slice(dir.length + 1).split(/[\\/]/);
    if (c.path.startsWith(dir) && rel.length > 1) out.add(rel[0]);
  }
  return [...out];
}

/** Converts the object at the cursor of fragment `index` (STR-018). */
export async function promoteObject(ctx: Context, index: number, parts: Parts | null): Promise<void> {
  const { t } = ctx;
  const f = ctx.model().fragments[index];
  if (!parts) {
    toast(t('Place the cursor in the table, image or diagram to convert.', 'Den Cursor in die Tabelle, das Bild oder das Diagramm setzen, das umgewandelt werden soll.'), true);
    return;
  }
  ctx.flush();
  let info: PromoteInfo;
  try {
    info = await rpc.call<PromoteInfo>('vdd/promoteInfo', { dir: f.dir, ...parts });
  } catch (e) {
    toast((e as Error).message, true);
    return;
  }
  const plan = (options: Options, links: unknown[] = []) => rpc.call<Plan>('vdd/planPromote', { dir: f.dir, ...parts, options, links });
  const options = await optionsDialog(ctx, f, info, plan);
  if (!options) return;
  if (!info.links.length) {
    await run(ctx, plan(options));
    return;
  }
  const object = options.caption || kindName(t, info.kind);
  linkDialog(ctx, info.links, {
    title: t('Links to the converted text', 'Links auf den umgewandelten Text'),
    intro: t(
      `“${info.target.name}” is referenced ${info.links.length} times. By default the links stay on it: it is the parent of the new elements.`,
      `„${info.target.name}“ wird ${info.links.length}-mal referenziert. Standardmäßig bleiben die Links darauf: Es ist das übergeordnete Element der neuen Elemente.`,
    ),
    choices: [
      { value: 'keep', label: t(`Keep: ${info.target.name} (parent)`, `Beibehalten: ${info.target.name} (übergeordnet)`) },
      { value: 'object', label: t(`New: ${object}`, `Neu: ${object}`) },
      ...(info.rest ? [{ value: 'rest', label: t('New: text after', 'Neu: Text danach') }] : []),
      { value: 'update', label: t('Other target…', 'Anderes Ziel…') },
      { value: 'remove', label: t('Remove link', 'Link entfernen') },
    ],
    exclude: (dir) => dir === f.dir,
    plan: (r) => plan(options, r.filter((x) => x.resolution.action !== 'keep').map((x) => ({ id: x.id, choice: x.resolution }))),
    preview: {
      note: (r) => {
        const kept = r.filter((x) => x.resolution.action === 'keep').length;
        return t(`Links: ${kept} left on “${info.target.name}”, ${r.length - kept} changed.`, `Links: ${kept} auf „${info.target.name}“ belassen, ${r.length - kept} geändert.`);
      },
      okLabel: t('Convert', 'Umwandeln'),
    },
  });
}
