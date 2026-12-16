// Structure operations in the visual editor: insert, move and delete
// fragments (STR-001, STR-002, STR-004, DEL-001 … DEL-003, EDT-012).

import { confirm, h, menu, MenuItem, modal, prompt, toast } from './dialog';
import { insertWithDialog } from './newfragment';
import { swapIds } from './swap';
import * as rpc from './rpc';
import { FragmentRef, fragmentSearch } from './search';
import type { DocFragment, DocumentModel } from './types';

export interface Context {
  model(): DocumentModel;
  t(en: string, de: string): string;
  /** Saves pending text edits before the structure changes. */
  flush(): void;
  /** Whether fragment `index` is shown as Markdown source. */
  isSource(index: number): boolean;
  /** Switches fragment `index` between visual and source editing (EDT-005). */
  toggleSource(index: number): void;
  /** Inserts a link at the cursor (REF-003). */
  insertLink(): void;
  /** Markdown before and from the cursor block of fragment `index` (STR-007). */
  splitParts(index: number): [string, string] | null;
  /** Further entries of the fragment menu (features.ts). */
}

export type Placement = 'before' | 'after' | 'first-child' | 'last-child';

export type NewContent =
  | { kind: 'section'; title: string }
  | { kind: 'text'; markdown: string; relations?: string[] }
  | { kind: 'figure'; caption: string; ext: string; data: string }
  | { kind: 'image'; ext: string; data: string }
  | { kind: 'diagram'; ext: string; source: string; caption: string }
  | { kind: 'table'; csv: string };


export interface ImpactItem {
  id: { path: string; byte: number };
  kind: 'text' | 'relation' | 'reference';
  rel: string | null;
  from: FragmentRef;
  to: FragmentRef;
}

export interface DeleteImpact {
  target: FragmentRef;
  count: number;
  links: ImpactItem[];
}

export interface Plan {
  edits: { path: string }[];
  renames: [string, string][];
  creates: { path: string }[];
  deletes: string[];
  focus?: string | null;
  /** The sort prefixes of a level ran out of digits (STR-002). */
  prefixChoice?: PrefixChoice;
}

/** Room left (`95_…`) or one more digit for every sibling (`010_` … `100_…`). */
export interface PrefixChoice {
  level: string;
  /** New directory in the room left; null: no room, the plan renames already. */
  gap: string | null;
  widened: string;
  renames: [string, string][];
}

/** Answer to the prefix question, remembered while the editor is open (STR-002). */
let prefixAnswer: 'gap' | 'widen' | null = null;

/** Forgets the remembered answer (tests). */
export function resetPrefixAnswer(): void {
  prefixAnswer = null;
}

const base = (p: string) => p.split(/[\\/]/).pop() ?? p;

/**
 * Resolves the prefix question of a plan (STR-002): asks once whether the
 * level gets one more digit or the room left is used, and remembers the
 * answer on request. With no room left the renames are always confirmed.
 * Null if cancelled.
 */
async function decidePrefix(ctx: Context, plan: Plan): Promise<Plan | null> {
  const c = plan.prefixChoice;
  if (!c) return plan;
  const { t } = ctx;
  const n = c.renames.length;
  if (!c.gap) {
    const ok = await confirm(
      t('Rename directories', 'Verzeichnisse umbenennen'),
      t(
        `No sort prefix is left on this level. ${n} directories will be renamed with git mv (URNs and links stay); the new fragment becomes ${base(c.widened)}.`,
        `Auf dieser Ebene ist kein Sortierpräfix mehr frei. ${n} Verzeichnisse werden mit git mv umbenannt (URNs und Links bleiben); das neue Fragment wird ${base(c.widened)}.`,
      ),
      t('Rename', 'Umbenennen'),
      t('Cancel', 'Abbrechen'),
    );
    return ok ? plan : null;
  }
  const answer =
    prefixAnswer ??
    (await new Promise<'gap' | 'widen' | null>((resolve) => {
      modal((close) => {
        const done = (v: 'gap' | 'widen' | null) => {
          if (v && remember.checked) prefixAnswer = v;
          close();
          resolve(v);
        };
        const remember = h('input', { type: 'checkbox' }) as HTMLInputElement;
        const widen = h('button', { class: 'vdd-primary' }, t(`Rename all (${n}× git mv)`, `Alle umbenennen (${n}× git mv)`));
        widen.addEventListener('click', () => done('widen'));
        const gap = h('button', {}, t(`Use ${base(c.gap!)}`, `${base(c.gap!)} verwenden`));
        gap.addEventListener('click', () => done('gap'));
        const cancel = h('button', {}, t('Cancel', 'Abbrechen'));
        cancel.addEventListener('click', () => done(null));
        const example = c.renames.slice(0, 3).map(([a, b]) => `${base(a)} → ${base(b)}`).join(', ');
        return h(
          'div',
          {},
          h('h2', {}, t('Sort prefixes', 'Sortierpräfixe')),
          h(
            'p',
            {},
            t(
              `The new fragment comes behind the largest two-digit prefix. Give every fragment of this level one more digit (${example} …, new ${base(c.widened)}) or use the room left (${base(c.gap!)}, no renames)?`,
              `Das neue Fragment kommt hinter den größten zweistelligen Präfix. Allen Fragmenten der Ebene eine Stelle mehr geben (${example} …, neu ${base(c.widened)}) oder den freien Platz nutzen (${base(c.gap!)}, keine Umbenennung)?`,
            ),
          ),
          h('label', {}, remember, t(' Remember while the editor is open', ' Merken, solange der Editor offen ist')),
          h('div', { class: 'vdd-buttons' }, cancel, gap, widen),
        );
      });
    }));
  if (!answer) return null;
  if (answer === 'gap') return { ...plan, prefixChoice: undefined };
  return rpc.call<Plan>('vdd/planWidened', plan);
}

/** Executes a structure plan after the prefix question; false if cancelled. */
export async function execute(ctx: Context, plan: Plan): Promise<boolean> {
  const decided = await decidePrefix(ctx, plan);
  if (!decided) return false;
  await rpc.execute(decided);
  return true;
}

function parentPath(relPath: string): string {
  const i = relPath.lastIndexOf('/');
  return i < 0 ? '' : relPath.slice(0, i);
}

/** Indices of the siblings of fragment `index` (including itself). */
export function siblings(m: DocumentModel, index: number): number[] {
  const f = m.fragments[index];
  if (f.depth === 0) return [index];
  const parent = parentPath(f.relPath);
  return m.fragments.map((x, i) => [x, i] as const).filter(([x]) => x.depth === f.depth && parentPath(x.relPath) === parent).map(([, i]) => i);
}

export async function run(ctx: Context, plan: Promise<Plan>): Promise<void> {
  ctx.flush();
  try {
    if (await execute(ctx, await plan)) done(ctx);
  } catch (e) {
    toast((e as Error).message, true);
  }
}

/** Confirmation with an undo button (EDT-013). */
function done(ctx: Context): void {
  const { t } = ctx;
  toast(t('Structure changed.', 'Struktur geändert.'), false, { label: t('Undo', 'Rückgängig'), run: () => void undoStructure(ctx) });
}

/** Undoes the last structure operation. */
export async function undoStructure(ctx: Context): Promise<void> {
  const { t } = ctx;
  try {
    const undone = await rpc.undoStructure();
    toast(undone ? t('Structure change undone.', 'Strukturänderung rückgängig gemacht.') : t('Nothing to undo.', 'Nichts rückgängig zu machen.'));
  } catch (e) {
    toast((e as Error).message, true);
  }
}

export function insert(ctx: Context, f: DocFragment, placement: Placement, content: NewContent): Promise<void> {
  return run(ctx, rpc.call<Plan>('vdd/planInsert', { dir: f.dir, placement, content }));
}

/** New section: heading, name and meta data in the create dialog (STR-015). */
export function insertSection(ctx: Context, f: DocFragment, placement: Placement): Promise<void> {
  return insertWithDialog(ctx, f, placement, 'section', (plan) => run(ctx, plan));
}

/** New text: name and meta data in the create dialog (STR-015). */
export function insertText(ctx: Context, f: DocFragment, placement: Placement): Promise<void> {
  return insertWithDialog(ctx, f, placement, 'text', (plan) => run(ctx, plan));
}

/** Image from a file or the clipboard; with caption it becomes a figure. */
export async function insertImage(ctx: Context, f: DocFragment, placement: Placement, image?: { ext: string; data: string }): Promise<void> {
  const { t } = ctx;
  const img = image ?? (await rpc.pickImage());
  if (!img) return;
  const caption = await prompt(
    t('Insert image', 'Bild einfügen'),
    t('Caption (empty: image without figure)', 'Beschriftung (leer: Bild ohne Abbildung)'),
    '',
    t('Insert', 'Einfügen'),
    t('Cancel', 'Abbrechen'),
  );
  if (caption === null) return;
  await insert(
    ctx,
    f,
    placement,
    caption.trim() ? { kind: 'figure', caption: caption.trim(), ext: img.ext, data: img.data } : { kind: 'image', ext: img.ext, data: img.data },
  );
}

export function move(ctx: Context, index: number, delta: -1 | 1): Promise<void> {
  const m = ctx.model();
  const sib = siblings(m, index);
  const pos = sib.indexOf(index);
  const other = sib[pos + delta];
  if (other === undefined) return Promise.resolve();
  // Numbered IDs are sorted by name: swap the IDs, after the preview (STR-016).
  if (numberedLevel(m, index) && NUMBERED.test(m.fragments[other].relPath.split('/').pop() ?? '')) {
    return swapIds(ctx, m.fragments[index].dir, m.fragments[other].dir, (plan) => run(ctx, plan));
  }
  return run(
    ctx,
    rpc.call<Plan>('vdd/planMove', {
      dir: m.fragments[index].dir,
      anchor: m.fragments[other].dir,
      placement: delta < 0 ? 'before' : 'after',
    }),
  );
}

/** Indents (becomes last child of the previous sibling) or outdents. */
export function nest(ctx: Context, index: number, inward: boolean): Promise<void> {
  const m = ctx.model();
  const f = m.fragments[index];
  if (inward) {
    const sib = siblings(m, index);
    const prev = sib[sib.indexOf(index) - 1];
    if (prev === undefined) return Promise.resolve();
    return run(ctx, rpc.call<Plan>('vdd/planMove', { dir: f.dir, anchor: m.fragments[prev].dir, placement: 'last-child' }));
  }
  const parent = m.fragments.findIndex((x) => x.relPath === parentPath(f.relPath) && x.depth === f.depth - 1);
  if (parent <= 0 && f.depth <= 1) return Promise.resolve();
  return run(ctx, rpc.call<Plan>('vdd/planMove', { dir: f.dir, anchor: m.fragments[parent].dir, placement: 'after' }));
}

// ------------------------------------------------------------------ delete

/** Delete with a dialog for incoming links (DEL-001) and a preview (DEL-002). */
export async function remove(ctx: Context, f: DocFragment): Promise<void> {
  const { t } = ctx;
  ctx.flush();
  let impact: DeleteImpact;
  try {
    impact = await rpc.call<DeleteImpact>('vdd/deleteImpact', { dir: f.dir });
  } catch (e) {
    toast((e as Error).message, true);
    return;
  }
  const what =
    impact.count > 1
      ? t(`"${impact.target.name}" and ${impact.count - 1} subfragments`, `„${impact.target.name}“ und ${impact.count - 1} Unterfragmente`)
      : `„${impact.target.name}“`;
  if (impact.links.length === 0) {
    if (await confirm(t('Delete', 'Löschen'), t(`Delete ${what}?`, `${what} löschen?`), t('Delete', 'Löschen'), t('Cancel', 'Abbrechen'))) {
      await run(ctx, rpc.call<Plan>('vdd/planDelete', { dir: f.dir, resolutions: [] }));
    }
    return;
  }
  deleteDialog(ctx, f, impact, what);
}

/** Options to reuse the link dialog for other operations (merge, LIN-002). */
export interface LinkDialogOptions {
  title: string;
  okLabel: string;
  /** Preselected target for "update". */
  preset?: FragmentRef;
  plan(resolutions: unknown[]): Promise<Plan>;
}

type Action = 'update' | 'break' | 'remove';

export function deleteDialog(ctx: Context, f: DocFragment, impact: DeleteImpact, what: string, opts?: LinkDialogOptions): void {
  const { t } = ctx;
  const actions = impact.links.map<Action>(() => 'update');
  let target: FragmentRef | null = opts?.preset ?? null;
  const title = opts?.title ?? t('Delete', 'Löschen');

  const actionSelect = (value: Action, onChange: (a: Action) => void) => {
    const s = h(
      'select',
      {},
      h('option', { value: 'update' }, t('Update', 'Aktualisieren')),
      h('option', { value: 'break' }, t('Break', 'Brechen')),
      h('option', { value: 'remove' }, t('Remove', 'Entfernen')),
    );
    s.value = value;
    s.addEventListener('change', () => onChange(s.value as Action));
    return s;
  };

  modal((close) => {
    const body = h('div', { class: 'vdd-delete' });
    const rowSelects: HTMLSelectElement[] = [];

    // Target for "update": search over all documents.
    const targetLabel = h('span', { class: 'vdd-target' }, target ? `→ ${target.name}` : t('no target chosen', 'kein Ziel gewählt'));
    const inside = (dir: string) => dir === f.dir || dir.startsWith(f.dir + '/') || dir.startsWith(f.dir + '\\');
    const finder = fragmentSearch({
      t,
      placeholder: t('Search new target…', 'Neues Ziel suchen…'),
      limit: 12,
      // The deleted fragment and its children cannot be the new target.
      filter: (found) => found.filter((x) => !inside(x.dir)),
      onPick: (r) => {
        target = r;
        targetLabel.textContent = `→ ${r.name}`;
        finder.clear();
      },
    });
    const search = finder.input;
    const results = finder.results;

    const all = actionSelect('update', (a) => {
      actions.fill(a);
      rowSelects.forEach((s) => (s.value = a));
    });

    // Links grouped by source fragment.
    const list = h('div', { class: 'vdd-impact' });
    const groups = new Map<string, number[]>();
    impact.links.forEach((l, i) => groups.set(l.from.aliasPath, [...(groups.get(l.from.aliasPath) ?? []), i]));
    for (const [, idx] of groups) {
      const from = impact.links[idx[0]].from;
      list.append(h('div', { class: 'vdd-impact-source' }, from.name, h('span', { class: 'vdd-hint' }, from.aliasPath)));
      for (const i of idx) {
        const l = impact.links[i];
        const kind = { text: t('Link', 'Link'), relation: t('Relation', 'Relation'), reference: t('Inclusion', 'Einbindung') }[l.kind];
        const s = actionSelect('update', (a) => (actions[i] = a));
        rowSelects.push(s);
        list.append(h('div', { class: 'vdd-impact-row' }, h('span', {}, `${kind}${l.rel ? ` (${l.rel})` : ''} → ${l.to.name}`), s));
      }
    }

    const cancel = h('button', {}, t('Cancel', 'Abbrechen'));
    cancel.addEventListener('click', close);
    const preview = h('button', { class: 'vdd-primary' }, t('Preview…', 'Vorschau…'));
    preview.addEventListener('click', async () => {
      if (actions.includes('update') && !target?.urn) {
        toast(t('Choose a new target for "Update" first.', 'Für „Aktualisieren“ zuerst ein neues Ziel wählen.'), true);
        search.focus();
        return;
      }
      const resolutions = impact.links.map((l, i) => ({
        id: l.id,
        resolution: actions[i] === 'update' ? { action: 'update', urn: target!.urn } : { action: actions[i] },
      }));
      try {
        const plan = opts ? await opts.plan(resolutions) : await rpc.call<Plan>('vdd/planDelete', { dir: f.dir, resolutions });
        close();
        previewDialog(ctx, plan, resolutions.length, what, opts?.okLabel);
      } catch (e) {
        toast((e as Error).message, true);
      }
    });

    body.append(
      h('h2', {}, title),
      h('p', {}, t(`${what} is referenced ${impact.links.length} times:`, `${what} wird ${impact.links.length}-mal referenziert:`)),
      h('div', { class: 'vdd-row' }, h('label', {}, t('For all links: ', 'Für alle Links: '), all)),
      h('div', { class: 'vdd-row' }, search, targetLabel),
      results,
      list,
      h('div', { class: 'vdd-buttons' }, cancel, preview),
    );
    return body;
  });
}

/** Shows what a plan changes before it is executed (DEL-002). */
export function previewDialog(ctx: Context, plan: Plan, links: number, what: string, okLabel?: string): void {
  const { t } = ctx;
  const root = ctx.model().dir;
  const rel = (p: string) => (p.startsWith(root) ? p.slice(root.length + 1) : p).replace(/\\/g, '/');
  modal((close) => {
    const files = [...new Set(plan.edits.map((e) => e.path))];
    const ok = h('button', { class: 'vdd-primary vdd-danger' }, okLabel ?? t('Delete', 'Löschen'));
    ok.addEventListener('click', async () => {
      close();
      try {
        if (await execute(ctx, plan)) done(ctx);
      } catch (e) {
        toast((e as Error).message, true);
      }
    });
    const cancel = h('button', {}, t('Cancel', 'Abbrechen'));
    cancel.addEventListener('click', close);
    const ul = h('ul', { class: 'vdd-plan' });
    for (const d of plan.deletes) ul.append(h('li', {}, t('delete ', 'löschen: '), h('code', {}, rel(d))));
    for (const p of files) ul.append(h('li', {}, t('change ', 'ändern: '), h('code', {}, rel(p))));
    return h(
      'div',
      {},
      h('h2', {}, t('Preview', 'Vorschau')),
      h('p', {}, t(`${what} will be removed; ${links} links are resolved as chosen.`, `${what} wird entfernt; ${links} Links werden wie gewählt behandelt.`)),
      ul,
      h('p', { class: 'vdd-hint' }, t('Deleted directories go to the trash.', 'Gelöschte Verzeichnisse landen im Papierkorb.')),
      h('div', { class: 'vdd-buttons' }, cancel, ok),
    );
  });
}

// --------------------------------------------------------------------- IDs

const NUMBERED = /^(.*?\D)(\d+)(!?)$/;

/** Whether the level of fragment `index` uses numbered IDs (`SN-01!`). */
export function numberedLevel(m: DocumentModel, index: number): boolean {
  const names = siblings(m, index).map((i) => m.fragments[i].relPath.split('/').pop() ?? '');
  return names.filter((n) => NUMBERED.test(n) && !/^\d+_/.test(n)).length * 2 >= names.length && names.length > 1;
}

/** Widens the IDs of a level by one digit after confirmation. */
export async function widenIds(ctx: Context, f: DocFragment): Promise<void> {
  const { t } = ctx;
  ctx.flush();
  let plan: Plan;
  try {
    plan = await rpc.call<Plan>('vdd/planWidenIds', { dir: f.dir });
  } catch (e) {
    toast((e as Error).message, true);
    return;
  }
  const base = (p: string) => p.split(/[\\/]/).pop();
  const example = plan.renames[0] ? `${base(plan.renames[0][0])} → ${base(plan.renames[0][1])}` : '';
  const ok = await confirm(
    t('Widen IDs', 'IDs erweitern'),
    t(
      `${plan.renames.length} directories of this level are renamed with git mv (e.g. ${example}). URNs and links stay unchanged; the visible IDs change.`,
      `${plan.renames.length} Verzeichnisse dieser Ebene werden mit git mv umbenannt (z. B. ${example}). URNs und Links bleiben unverändert, die sichtbaren IDs ändern sich.`,
    ),
    t('Rename', 'Umbenennen'),
    t('Cancel', 'Abbrechen'),
  );
  if (ok) await run(ctx, Promise.resolve(plan));
}

