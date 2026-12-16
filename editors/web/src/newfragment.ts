// Create dialog for new sections and texts (STR-015): name and meta data
// are entered before the fragment exists. By default the fields are taken
// from the neighbour as before; a fragment type from the configuration
// folders (SCH-008, SCH-009: .vdd/types, included and shipped folders) can
// be chosen instead and brings its own fields and defaults.
//
// dd:urn:uuid:d4ad5296-01a5-4192-993c-579cc8399180?rel=implement
// dd:urn:uuid:fea22da2-e12f-4523-a6a2-9be1ac9dc2c6?rel=implement

import { h, modal, prompt, toast } from './dialog';
import { fieldLabel, valueLabel } from './metaform';
import * as rpc from './rpc';
import type { Context, NewContent, Placement, Plan } from './structure';
import type { DocFragment } from './types';

export interface FormField {
  key: string;
  values: string[];
  pattern: string | null;
  multiple: boolean;
  complex: boolean;
  doc: string | null;
  value: unknown;
}

export interface TypeForm {
  name: string;
  description: string;
  kind: '' | 'section' | 'text';
  origin: 'project' | 'include' | 'personal' | 'builtin';
  dir: string;
  fields: FormField[];
}

export interface NewFragmentForm {
  id: string | null;
  neighbour: FormField[];
  types: TypeForm[];
  typesDir: string;
  warnings: string[];
}

/** What the dialog sends to `vdd/planInsert`. */
export interface InsertRequest {
  content: NewContent;
  alias?: string;
  meta: Record<string, unknown>;
  fragmentType?: string;
}

type T = Context['t'];

function valueText(v: unknown): string {
  if (v === null || v === undefined) return '';
  if (Array.isArray(v)) return v.map(String).join(', ');
  if (typeof v === 'object') return JSON.stringify(v);
  return String(v);
}

export function originLabel(t: T, origin: TypeForm['origin']): string {
  switch (origin) {
    case 'project':
      return t('project', 'Projekt');
    case 'include':
      return t('included folder', 'eingebundener Ordner');
    case 'personal':
      return t('personal folder', 'persönlicher Ordner');
    default:
      return t('shipped', 'mitgeliefert');
  }
}

/**
 * Shows the create dialog; resolves with the request or null (cancelled).
 * `kind` is what the menu entry asked for; a type may change it.
 */
export function createDialog(t: T, form: NewFragmentForm, kind: 'section' | 'text'): Promise<InsertRequest | null> {
  return new Promise((resolve) => {
    modal((close) => {
      const done = (r: InsertRequest | null) => {
        close();
        resolve(r);
      };
      const heading = h('h2', {});
      const typeSel = h(
        'select',
        { id: 'vdd-new-type' },
        h('option', { value: '' }, t('Like the neighbour (default)', 'Wie Nachbarelement (Standard)')),
        ...form.types.map((ty, i) => h('option', { value: String(i) }, `${ty.name} (${originLabel(t, ty.origin)})`)),
      );
      const typeHint = h('span', { class: 'vdd-hint' });
      const title = h('input', { type: 'text', id: 'vdd-new-title' });
      const titleRow = [h('label', { class: 'vdd-meta-label', for: 'vdd-new-title' }, t('Heading', 'Überschrift')), title];
      const name = h('input', { type: 'text', id: 'vdd-new-name' });
      if (form.id) name.value = form.id;
      const grid = h('div', { class: 'vdd-meta-grid' });
      const fieldsBox = h('div', { class: 'vdd-meta-grid' });
      let reads = new Map<string, { fd: FormField; read: () => string }>();

      const current = (): TypeForm | null => (typeSel.value === '' ? null : form.types[Number(typeSel.value)]);
      const effectiveKind = (): 'section' | 'text' => current()?.kind || kind;

      const control = (fd: FormField): { el: HTMLElement; read: () => string } => {
        const initial = valueText(fd.value);
        const id = `vdd-new-${fd.key.replace(/[^A-Za-z0-9]/g, '-')}`;
        if (fd.values.length && !fd.multiple) {
          const sel = h('select', { id }, h('option', { value: '' }, t('not set', 'nicht festgelegt')), ...fd.values.map((v) => h('option', { value: v }, valueLabel(t, fd.key, v))));
          if (initial && !fd.values.includes(initial)) sel.append(h('option', { value: initial }, initial));
          sel.value = initial;
          return { el: sel, read: () => sel.value };
        }
        const input = h('input', { type: 'text', id });
        input.value = initial;
        if (fd.multiple) input.setAttribute('placeholder', t('comma separated', 'mit Komma getrennt'));
        else if (fd.pattern) input.setAttribute('placeholder', fd.pattern);
        return { el: input, read: () => input.value.trim() };
      };

      const render = () => {
        const ty = current();
        const k = effectiveKind();
        heading.textContent = k === 'section' ? t('New section', 'Neuer Abschnitt') : t('New text', 'Neuer Text');
        typeHint.textContent = ty ? ty.description : '';
        for (const el of titleRow) el.hidden = k !== 'section';
        name.placeholder = form.id ? '' : k === 'section' ? t('automatic from the heading', 'automatisch aus der Überschrift') : t('automatic', 'automatisch');
        fieldsBox.replaceChildren();
        reads = new Map();
        const fields = ty ? ty.fields : form.neighbour;
        for (const fd of fields.filter((x) => !x.complex)) {
          const c = control(fd);
          reads.set(fd.key, { fd, read: c.read });
          const label = h('label', { class: 'vdd-meta-label', for: c.el.id }, fieldLabel(t, fd.key));
          label.title = fd.doc ? `${fd.doc}\n(${fd.key})` : fd.key;
          fieldsBox.append(label, c.el);
        }
        if (!fields.length) fieldsBox.append(h('span', { class: 'vdd-hint' }, t('no meta data fields', 'keine Metadatenfelder')));
      };
      typeSel.addEventListener('change', render);

      const submit = () => {
        const k = effectiveKind();
        const heading = title.value.trim();
        if (k === 'section' && !heading) {
          toast(t('The section needs a heading.', 'Der Abschnitt braucht eine Überschrift.'), true);
          title.focus();
          return;
        }
        const meta: Record<string, unknown> = {};
        for (const [key, { fd, read }] of reads) {
          const v = read();
          if (fd.pattern && v && !fd.multiple && !new RegExp(`^(?:${fd.pattern})$`).test(v)) {
            toast(t(`${fieldLabel(t, key)}: value does not match ${fd.pattern}`, `${fieldLabel(t, key)}: Wert passt nicht zum Muster ${fd.pattern}`), true);
            return;
          }
          if (!v) continue;
          meta[key] = fd.multiple ? v.split(',').map((s) => s.trim()).filter(Boolean) : v;
        }
        const ty = current();
        const alias = name.value.trim();
        done({
          content: k === 'section' ? { kind: 'section', title: heading } : { kind: 'text', markdown: '' },
          // On numbered levels the suggested ID is the default numbering.
          alias: alias && alias !== form.id ? alias : undefined,
          meta,
          fragmentType: ty ? ty.dir : undefined,
        });
      };

      const card = h('div', { class: 'vdd-new-fragment' });
      card.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && (e.target as HTMLElement).tagName === 'INPUT') {
          e.preventDefault();
          submit();
        }
      });
      grid.append(
        h('label', { class: 'vdd-meta-label', for: 'vdd-new-type' }, t('Type', 'Typ')),
        h('div', {}, typeSel, typeHint),
        ...titleRow,
        h('label', { class: 'vdd-meta-label', for: 'vdd-new-name' }, form.id ? 'ID' : t('Name', 'Name')),
        name,
      );
      const ok = h('button', { type: 'button', class: 'vdd-primary' }, t('Create', 'Anlegen'));
      ok.addEventListener('click', submit);
      const cancel = h('button', { type: 'button' }, t('Cancel', 'Abbrechen'));
      cancel.addEventListener('click', () => done(null));
      const hint = h(
        'p',
        { class: 'vdd-hint' },
        t(`Own fragment types: ${form.typesDir} (or ⋯ → Arrange → Save as fragment type…)`, `Eigene Fragmenttypen: ${form.typesDir} (oder ⋯ → Anordnen → Als Fragmenttyp speichern…)`),
      );
      card.append(
        heading,
        grid,
        h('h3', {}, t('Meta data', 'Metadaten')),
        fieldsBox,
        ...form.warnings.map((w) => h('p', { class: 'vdd-hint vdd-warning' }, w)),
        hint,
        h('div', { class: 'vdd-buttons' }, cancel, ok),
      );
      render();
      setTimeout(() => (effectiveKind() === 'section' ? title : form.id ? typeSel : name).focus(), 0);
      return card;
    });
  });
}

/** New section or text with the create dialog (STR-015). */
export async function insertWithDialog(ctx: Context, f: DocFragment, placement: Placement, kind: 'section' | 'text', run: (plan: Promise<Plan>) => Promise<void>): Promise<void> {
  const { t } = ctx;
  let form: NewFragmentForm | null = null;
  try {
    form = await rpc.call<NewFragmentForm>('vdd/newFragmentForm', { dir: f.dir, placement });
  } catch {
    form = null;
  }
  if (!form || !Array.isArray(form.types)) {
    // Older servers: as before (heading only, text without dialog).
    if (kind === 'section') {
      const title = await prompt(t('New section', 'Neuer Abschnitt'), t('Heading', 'Überschrift'), '', t('Insert', 'Einfügen'), t('Cancel', 'Abbrechen'));
      if (title?.trim()) await run(rpc.call<Plan>('vdd/planInsert', { dir: f.dir, placement, content: { kind: 'section', title: title.trim() } }));
    } else {
      await run(rpc.call<Plan>('vdd/planInsert', { dir: f.dir, placement, content: { kind: 'text', markdown: '' } }));
    }
    return;
  }
  const req = await createDialog(t, form, kind);
  if (!req) return;
  await run(rpc.call<Plan>('vdd/planInsert', { dir: f.dir, placement, ...req }));
}

/** Saves a fragment with its subfragments as a fragment type of the project (SCH-009). */
export async function saveAsType(ctx: Context, f: DocFragment, run: (plan: Promise<Plan>) => Promise<void>): Promise<void> {
  const { t } = ctx;
  const title = t('Save as fragment type', 'Als Fragmenttyp speichern');
  const name = await prompt(title, t('Name of the type (shown in the create dialog)', 'Name des Typs (erscheint im Anlege-Dialog)'), f.name, t('Next', 'Weiter'), t('Cancel', 'Abbrechen'));
  if (!name?.trim()) return;
  const description = await prompt(title, t('Description (optional)', 'Beschreibung (optional)'), '', t('Save', 'Speichern'), t('Cancel', 'Abbrechen'));
  if (description === null) return;
  await run(rpc.call<Plan>('vdd/planSaveType', { dir: f.dir, name: name.trim(), description }));
}
