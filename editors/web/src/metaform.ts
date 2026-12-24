// Meta data dialog (EDT-009, STR-005, SCH-003, REF-004): readable labels and
// values instead of schema keys, only the schemas that apply to the element,
// rarely used fields on request, relations with display names.
//
// dd:urn:uuid:7b689552-5caa-43a0-ae48-85ddb1ceab0e?rel=implement

import { h, menu, modal, toast } from './dialog';
import type { Ctx } from './features';
import { pickTarget } from './picker';
import * as rpc from './rpc';
import { Plan, run } from './structure';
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

export interface MetaForm {
  fields: FormField[];
  schemas: { prefix: string; namespace: string; declared: boolean; docUrn: string | null; docDir: string | null }[];
  itemType: string | null;
  classes: string[];
  metaFile: string | null;
  views: string[];
  /** Values of `type` from the fragment types and the workspace (SCH-009). */
  types?: TypeSuggestion[];
}

interface TypeSuggestion {
  value: string;
  name: string | null;
  schemas: string[];
}

type T = Ctx['t'];
type Labels = Record<string, [string, string]>;

/** Field labels (English, German); unknown keys fall back to the key. */
const FIELD_LABELS: Labels = {
  type: ['Type', 'Typ'],
  author: ['Author', 'Autor'],
  date: ['Date', 'Datum'],
  publisher: ['Publisher', 'Herausgeber'],
  shortName: ['Short name', 'Kurzname'],
  shortText: ['Short title', 'Kurztitel'],
  view: ['Views', 'Views'],
  language: ['Language', 'Sprache'],
  classification: ['Classification', 'Klassifikation'],
  link: ['Links', 'Links'],
  'req:status': ['Status', 'Status'],
  'req:priority': ['Priority', 'Priorität'],
  'req:verification': ['Verification', 'Nachweis'],
  'req:category': ['Category', 'Kategorie'],
  'req:rationale': ['Rationale', 'Begründung'],
  'req:release': ['Release', 'Release'],
  'tc:status': ['Status', 'Status'],
  'tc:level': ['Test level', 'Teststufe'],
  'tc:automation': ['Execution', 'Ausführung'],
  'tc:result': ['Result', 'Ergebnis'],
  'glo:term': ['Term', 'Begriff'],
  'glo:abbr': ['Abbreviation', 'Abkürzung'],
  'glo:desc': ['Description', 'Beschreibung'],
};

/** Value labels per field (English, German); unknown values are shown as they are. */
const VALUE_LABELS: Record<string, Labels> = {
  'req:status': {
    draft: ['Draft', 'Entwurf'],
    proposed: ['Proposed', 'Vorgeschlagen'],
    approved: ['Approved', 'Freigegeben'],
    implemented: ['Implemented', 'Umgesetzt'],
    verified: ['Verified', 'Verifiziert'],
    rejected: ['Rejected', 'Abgelehnt'],
    obsolete: ['Obsolete', 'Obsolet'],
  },
  'req:priority': { must: ['Must', 'Muss'], should: ['Should', 'Soll'], could: ['Could', 'Kann'], wont: ["Won't", 'Nicht'] },
  'req:verification': {
    inspection: ['Inspection', 'Inspektion'],
    analysis: ['Analysis', 'Analyse'],
    demonstration: ['Demonstration', 'Vorführung'],
    test: ['Test', 'Test'],
  },
  'req:category': {
    functional: ['Functional', 'Funktional'],
    'non-functional': ['Non-functional', 'Nicht funktional'],
    interface: ['Interface', 'Schnittstelle'],
    constraint: ['Constraint', 'Randbedingung'],
  },
  'tc:status': { draft: ['Draft', 'Entwurf'], approved: ['Approved', 'Freigegeben'], obsolete: ['Obsolete', 'Obsolet'] },
  'tc:level': { unit: ['Unit', 'Modul'], integration: ['Integration', 'Integration'], system: ['System', 'System'], acceptance: ['Acceptance', 'Abnahme'] },
  'tc:automation': { manual: ['Manual', 'Manuell'], automated: ['Automated', 'Automatisiert'] },
  'tc:result': { open: ['Open', 'Offen'], passed: ['Passed', 'Bestanden'], failed: ['Failed', 'Fehlgeschlagen'], blocked: ['Blocked', 'Blockiert'] },
  language: { en_US: ['English', 'Englisch'], de_DE: ['German', 'Deutsch'] },
  classification: {
    public: ['Public', 'Öffentlich'],
    'company-internal': ['Company internal', 'Firmenintern'],
    'company-confidential': ['Confidential', 'Vertraulich'],
    'strictly-company-confidential': ['Strictly confidential', 'Streng vertraulich'],
    'vs-nfd': ['VS-NfD', 'VS-NfD'],
  },
};

/** Schema groups (English, German). */
const SCHEMA_LABELS: Labels = {
  '': ['General', 'Allgemein'],
  req: ['Requirement', 'Anforderung'],
  tc: ['Test case', 'Testfall'],
  glo: ['Glossary', 'Glossar'],
  bib: ['Bibliography', 'Literatur'],
  kdm: ['DOORS', 'DOORS'],
};

/**
 * Schema of a meta data type: from the fragment types of the configuration
 * folders and the elements of the workspace (SCH-009), not a fixed table.
 */
export function typeSchema(types: TypeSuggestion[] | undefined, type: string | null): string | undefined {
  const s = type ? types?.find((x) => x.value === type) : undefined;
  return s?.schemas[0];
}

/** Display name of a type value: the name of the fragment type that sets it. */
function typeName(types: TypeSuggestion[] | undefined, value: string): string | null {
  return types?.find((x) => x.value === value)?.name ?? null;
}

/** Relation types (outgoing; English, German). */
const REL_LABELS: Labels = {
  see: ['see', 'siehe'],
  refine: ['refines', 'verfeinert'],
  implement: ['implements', 'implementiert'],
  verify: ['verifies', 'verifiziert'],
  test: ['tests', 'testet'],
  use: ['uses', 'verwendet'],
  apply: ['applies', 'wendet an'],
  describe: ['describes', 'beschreibt'],
  derive: ['derives from', 'leitet ab von'],
  satisfy: ['satisfies', 'erfüllt'],
  source: ['source', 'Quelle'],
  target: ['target', 'Ziel'],
};

/** Always shown in the general group; other general fields only when set or added. */
const GENERAL_SHOWN = ['shortText', 'type', 'date'];

const ITEM_TYPES: Labels = { article: ['Article', 'Artikel'], figure: ['Figure', 'Abbildung'], li: ['List item', 'Listenpunkt'] };

const label = (t: T, labels: Labels, key: string, fallback = key) => (labels[key] ? t(labels[key][0], labels[key][1]) : fallback);

export function fieldLabel(t: T, key: string): string {
  return label(t, FIELD_LABELS, key, key.includes(':') ? key.split(':')[1] : key);
}

export function valueLabel(t: T, key: string, value: string): string {
  return label(t, VALUE_LABELS[key] ?? {}, value, value);
}

export function relLabel(t: T, rel: string | null): string {
  return rel ? label(t, REL_LABELS, rel, rel) : t('link', 'Link');
}

export function valueText(v: unknown): string {
  if (v === null || v === undefined) return '';
  if (Array.isArray(v)) return v.map(String).join(', ');
  if (typeof v === 'object') return JSON.stringify(v);
  return String(v);
}

const prefixOf = (key: string) => (key.includes(':') ? key.split(':')[0] : '');

/**
 * The schema groups shown at first: general, the schema of the element's
 * type and every schema with a value; the others wait under "Advanced".
 */
export function visibleGroups(form: { fields: { key: string; value: unknown }[]; types?: TypeSuggestion[] }, type: string | null): Set<string> {
  const shown = new Set<string>(['']);
  for (const s of type ? (form.types?.find((x) => x.value === type)?.schemas ?? []) : []) shown.add(s);
  for (const fd of form.fields) if (valueText(fd.value)) shown.add(prefixOf(fd.key));
  return shown;
}

/** Known fields in the order of the schemas (FIELD_LABELS), others after them by name. */
export function orderFields<F extends { key: string }>(fields: F[]): F[] {
  const known = Object.keys(FIELD_LABELS);
  const rank = (k: string) => (known.includes(k) ? known.indexOf(k) : known.length);
  return [...fields].sort((a, b) => rank(a.key) - rank(b.key) || a.key.localeCompare(b.key));
}

/** Few short choices are a segmented control, otherwise a selection list. */
function segmented(t: T, fd: FormField): boolean {
  return fd.values.length <= 4 && fd.values.reduce((n, v) => n + valueLabel(t, fd.key, v).length, 0) <= 20;
}

/**
 * Input of one field. It fires `change` when a value is chosen or a text is
 * left, also for the segmented control (the info panel saves then, EDT-023).
 */
export function fieldControl(t: T, form: MetaForm, fd: FormField, prefix: string): { el: HTMLElement; read: () => string; focus: HTMLElement } {
  const initial = valueText(fd.value);
  const id = `${prefix}-${fd.key.replace(/[^A-Za-z0-9]/g, '-')}`;
  if (fd.complex) {
    const el = h('span', { class: 'vdd-hint', id }, initial ? t('structured – edit in the source (meta file)', 'strukturiert – im Quelltext bearbeiten (Metadatei)') : '–');
    return { el, read: () => initial, focus: el };
  }
  if (fd.key === 'view') {
    const boxes = form.views.map((v) => {
      const b = h('input', { type: 'checkbox', value: v, id: `${id}-${v.replace(/[^A-Za-z0-9]/g, '-')}` });
      b.checked = Array.isArray(fd.value) ? (fd.value as unknown[]).includes(v) : fd.value === v;
      return b;
    });
    const extra = h('input', { type: 'text', id, placeholder: t('new views, comma separated', 'neue Views, mit Komma getrennt') });
    const el = h('div', { class: 'vdd-meta-views' }, ...boxes.map((b) => h('label', { class: 'vdd-meta-check' }, b, b.value)), extra);
    return {
      el,
      read: () => [...boxes.filter((b) => b.checked).map((b) => b.value), ...extra.value.split(',').map((s) => s.trim()).filter(Boolean)].join(', '),
      focus: boxes[0] ?? extra,
    };
  }
  if (fd.values.length && !fd.multiple && segmented(t, fd)) {
    let current = initial;
    const buttons = fd.values.map((v) => {
      const b = h('button', { type: 'button', role: 'radio', 'aria-checked': String(v === current) }, valueLabel(t, fd.key, v));
      b.title = v;
      b.addEventListener('click', () => {
        // Clicking the chosen value again clears the field.
        current = current === v ? '' : v;
        for (const [i, x] of buttons.entries()) x.setAttribute('aria-checked', String(fd.values[i] === current));
        el.dispatchEvent(new Event('change', { bubbles: true }));
      });
      return b;
    });
    const el = h('div', { class: 'vdd-segmented', role: 'radiogroup', id, 'aria-label': fieldLabel(t, fd.key) }, ...buttons);
    if (initial && !fd.values.includes(initial)) el.append(h('span', { class: 'vdd-hint' }, initial));
    return { el, read: () => current, focus: buttons[0] };
  }
  if (fd.values.length && !fd.multiple) {
    const sel = h('select', { id }, h('option', { value: '' }, t('not set', 'nicht festgelegt')), ...fd.values.map((v) => h('option', { value: v }, valueLabel(t, fd.key, v))));
    if (initial && !fd.values.includes(initial)) sel.append(h('option', { value: initial }, initial));
    sel.value = initial;
    sel.classList.toggle('vdd-unset', !sel.value);
    sel.addEventListener('change', () => sel.classList.toggle('vdd-unset', !sel.value));
    return { el: sel, read: () => sel.value, focus: sel };
  }
  const long = /rationale|desc/.test(fd.key);
  const input = long ? h('textarea', { id, rows: '2' }) : h('input', { type: 'text', id });
  input.value = initial;
  if (fd.multiple) input.setAttribute('placeholder', t('comma separated', 'mit Komma getrennt'));
  else if (fd.key === 'req:rationale') input.setAttribute('placeholder', t('Why is this required?', 'Warum wird das gefordert?'));
  else if (fd.key === 'date') input.setAttribute('placeholder', 'JJJJ-MM-TT');
  else if (fd.pattern) input.setAttribute('placeholder', fd.pattern);
  if (fd.key === 'type') {
    const list = h('datalist', { id: `${id}-list` }, ...(form.types ?? []).map((s) => h('option', { value: s.value }, s.name ?? s.value)));
    input.setAttribute('list', list.id);
    const hint = h('span', { class: 'vdd-hint' });
    const update = () => (hint.textContent = typeName(form.types, input.value.trim()) ?? '');
    input.addEventListener('input', update);
    update();
    return { el: h('div', { class: 'vdd-meta-type' }, input, hint, list), read: () => input.value.trim(), focus: input };
  }
  return { el: input, read: () => input.value.trim(), focus: input };
}

/** Value of a field for `vdd/planMeta` from the text of its input. */
export function fieldValue(fd: FormField, text: string): unknown {
  return fd.multiple || fd.key === 'view' ? text.split(',').map((s) => s.trim()).filter(Boolean) : text || null;
}

/** Message if a text does not match the pattern of its field. */
export function fieldError(t: T, fd: FormField, text: string): string | null {
  if (!fd.pattern || !text || fd.multiple || new RegExp(`^(?:${fd.pattern})$`).test(text)) return null;
  return t(`${fieldLabel(t, fd.key)}: value does not match ${fd.pattern}`, `${fieldLabel(t, fd.key)}: Wert passt nicht zum Muster ${fd.pattern}`);
}

/** Fields for a short form (EDT-023): the groups in use, general ones only if usual or set. */
export function shortFields(form: MetaForm): FormField[] {
  const type = valueText(form.fields.find((x) => x.key === 'type')?.value) || null;
  const groups = visibleGroups(form, type);
  const own = typeSchema(form.types, type);
  // As in the dialog: the schema of the type, other schemas, then the usual general fields.
  const rank = (fd: FormField) => {
    const p = prefixOf(fd.key);
    if (p) return p === own ? 0 : 1;
    return GENERAL_SHOWN.includes(fd.key) ? 2 + GENERAL_SHOWN.indexOf(fd.key) : 2 + GENERAL_SHOWN.length;
  };
  return orderFields(form.fields)
    .filter((fd) => !fd.complex && groups.has(prefixOf(fd.key)) && (prefixOf(fd.key) !== '' || GENERAL_SHOWN.includes(fd.key) || !!valueText(fd.value)))
    .sort((a, b) => rank(a) - rank(b));
}

/** Meta data dialog of a fragment (EDT-009, STR-005, SCH-003, REF-004). */
export async function metaForm(ctx: Ctx, f: DocFragment): Promise<void> {
  const { t } = ctx;
  let form: MetaForm;
  try {
    form = await rpc.call<MetaForm>('vdd/metaForm', { dir: f.dir });
  } catch (e) {
    toast((e as Error).message, true);
    return;
  }
  const typeValue = valueText(form.fields.find((x) => x.key === 'type')?.value) || null;
  const shownGroups = visibleGroups(form, typeValue);

  modal((close) => {
    const inputs = new Map<string, () => string>();
    const body = h('div', { class: 'vdd-meta-body' });

    // ------------------------------------------------------------ fields
    const control = (fd: FormField) => fieldControl(t, form, fd, 'vdd-meta');

    /** Adds a field row (label left, control right) to a grid. */
    const addRow = (grid: HTMLElement, fd: FormField, before: Node | null = null): HTMLElement => {
      const c = control(fd);
      inputs.set(fd.key, c.read);
      const name = h('label', { class: 'vdd-meta-label', for: c.focus.id || c.el.id }, fieldLabel(t, fd.key));
      name.title = fd.doc ? `${fd.doc}\n(${fd.key})` : fd.key;
      grid.insertBefore(name, before);
      grid.insertBefore(c.el, before);
      return c.focus;
    };

    const section = (title: string, ...extra: (Node | null)[]) =>
      h('section', { class: 'vdd-meta-section' }, h('div', { class: 'vdd-meta-section-head' }, h('h3', {}, title), ...extra));

    const schemaLink = (prefix: string) => {
      const s = form.schemas.find((x) => x.prefix === prefix);
      if (!s?.docDir) return null;
      const link = h('button', { type: 'button', class: 'vdd-linkbutton' }, t('Show schema', 'Schema anzeigen'));
      link.addEventListener('click', () => {
        close();
        ctx.openFragment(s.docDir!);
      });
      return link;
    };

    // Groups: the type's schema first, then other used schemas, then general.
    const byPrefix = new Map<string, FormField[]>();
    for (const fd of orderFields(form.fields)) {
      const p = prefixOf(fd.key);
      if (!byPrefix.has(p)) byPrefix.set(p, []);
      byPrefix.get(p)!.push(fd);
    }
    const ownSchema = typeSchema(form.types, typeValue);
    const prefixes = [...byPrefix.keys()].filter((p) => p).sort((a, b) => Number(b === ownSchema) - Number(a === ownSchema) || a.localeCompare(b));
    const hiddenGroups: string[] = [];

    const schemaSection = (p: string) => {
      const sec = section(label(t, SCHEMA_LABELS, p, p), schemaLink(p));
      const grid = h('div', { class: 'vdd-meta-grid' });
      for (const fd of byPrefix.get(p)!) addRow(grid, fd);
      sec.append(grid);
      return sec;
    };
    for (const p of prefixes) {
      if (shownGroups.has(p)) body.append(schemaSection(p));
      else hiddenGroups.push(p);
    }

    // General fields: the usual ones and those with a value; others on request.
    const general = section(t('General', 'Allgemein'));
    const generalGrid = h('div', { class: 'vdd-meta-grid' });
    general.append(generalGrid);
    const generalFields = byPrefix.get('') ?? [];
    const offered = generalFields.filter((fd) => !GENERAL_SHOWN.includes(fd.key) && !valueText(fd.value) && !fd.complex);
    for (const key of GENERAL_SHOWN) {
      const fd = generalFields.find((x) => x.key === key);
      if (fd) addRow(generalGrid, fd);
    }
    for (const fd of generalFields) if (!GENERAL_SHOWN.includes(fd.key) && !offered.includes(fd) && (valueText(fd.value) || !fd.complex)) addRow(generalGrid, fd);
    if (offered.length) {
      const add = h('button', { type: 'button', class: 'vdd-meta-add' }, `+ ${t('Add field', 'Feld hinzufügen')}: ${offered.map((fd) => fieldLabel(t, fd.key)).join(', ')}`);
      add.addEventListener('click', () => {
        menu(
          add,
          offered.map((fd) => ({
            label: fieldLabel(t, fd.key),
            tip: fd.doc ?? undefined,
            run: () => {
              addRow(generalGrid, fd).focus();
              offered.splice(offered.indexOf(fd), 1);
              if (offered.length) add.textContent = `+ ${t('Add field', 'Feld hinzufügen')}: ${offered.map((x) => fieldLabel(t, x.key)).join(', ')}`;
              else add.remove();
            },
          })),
        );
      });
      general.append(add);
    }
    body.append(general);

    // ------------------------------------------------------------ relations
    const relAdd: { raw: string; name: string; rel: string | null }[] = [];
    const relRemove = new Set<string>();
    const relList = h('div', { class: 'vdd-meta-relations' });
    const relRow = (rel: string | null, target: string, extra: Node | null, cls = '') =>
      h('div', { class: `vdd-meta-relation ${cls}` }, h('span', { class: 'vdd-meta-chip' }, relLabel(t, rel)), h('span', { class: 'vdd-meta-rel-target' }, target), extra);
    const drawRelations = () => {
      relList.textContent = '';
      const own = f.links.filter((l) => l.kind === 'relation');
      for (const l of own) {
        const gone = relRemove.has(l.raw);
        const del = h('button', { type: 'button', class: 'vdd-icon-button', 'aria-label': gone ? t('Undo', 'Rückgängig') : t('Remove relation', 'Relation entfernen'), title: gone ? t('Undo', 'Rückgängig') : t('Remove', 'Entfernen') }, gone ? '↶' : '✕');
        del.addEventListener('click', () => {
          if (gone) relRemove.delete(l.raw);
          else relRemove.add(l.raw);
          drawRelations();
        });
        const target = l.targetName ?? l.targetLabel ?? t('Target not found', 'Ziel nicht gefunden');
        relList.append(relRow(l.rel, target, del, gone ? 'vdd-removed' : ''));
      }
      for (const a of relAdd) {
        const del = h('button', { type: 'button', class: 'vdd-icon-button', 'aria-label': t('Remove relation', 'Relation entfernen') }, '✕');
        del.addEventListener('click', () => {
          relAdd.splice(relAdd.indexOf(a), 1);
          drawRelations();
        });
        relList.append(relRow(a.rel, a.name, del, 'vdd-added'));
      }
      if (!own.length && !relAdd.length) relList.append(h('div', { class: 'vdd-hint' }, t('No relations of its own', 'Keine eigenen Relationen')));
      const incoming = f.incomingLinks.filter((l) => l.kind === 'relation');
      if (incoming.length) {
        relList.append(h('div', { class: 'vdd-meta-incoming-head' }, t('Incoming', 'Eingehend')));
        for (const l of incoming) {
          // The name is already qualified with its document when it is another one.
          const doc = l.fromDocument && !l.sameArticle && !l.fromName.includes(l.fromDocument) ? ` · ${l.fromDocument}` : '';
          relList.append(relRow(l.rel, `${l.fromName}${doc}`, null, 'vdd-incoming'));
        }
      }
    };
    drawRelations();
    const addRel = h('button', { type: 'button' }, t('Add relation…', 'Relation hinzufügen…'));
    addRel.addEventListener('click', async () => {
      const picked = await pickTarget(t);
      if (picked?.target.urn) {
        relAdd.push({ raw: `dd:${picked.target.urn}${picked.rel ? `?rel=${picked.rel}` : ''}`, name: picked.target.name, rel: picked.rel });
        drawRelations();
      }
    });
    const relations = section(t('Relations', 'Relationen'));
    relations.append(relList, h('div', { class: 'vdd-meta-actions' }, addRel));
    body.append(relations);

    // ------------------------------------------------------------ advanced
    const typeSel = h('select', { id: 'vdd-meta-itemtype' }, h('option', { value: '' }, t('from the content', 'aus dem Inhalt')), ...Object.keys(ITEM_TYPES).map((x) => h('option', { value: x }, label(t, ITEM_TYPES, x))));
    if (form.itemType && !ITEM_TYPES[form.itemType]) typeSel.append(h('option', { value: form.itemType }, form.itemType));
    typeSel.value = form.itemType ?? '';
    const classes = h('input', { type: 'text', id: 'vdd-meta-classes', placeholder: 'prelim, wide, …' });
    classes.value = form.classes.join(', ');
    const advGrid = h(
      'div',
      { class: 'vdd-meta-grid' },
      h('label', { class: 'vdd-meta-label', for: typeSel.id, title: 'type.txt' }, t('Element kind', 'Elementart')),
      typeSel,
      h('label', { class: 'vdd-meta-label', for: classes.id, title: 'class.list' }, t('Classes', 'Klassen')),
      classes,
    );
    const advanced = h('details', { class: 'vdd-meta-section vdd-meta-advanced' });
    const summaryParts = [t('display', 'Darstellung')];
    if (hiddenGroups.length || form.schemas.some((s) => !s.declared)) summaryParts.push(t('further schemas', 'weitere Schemata'));
    advanced.append(h('summary', {}, h('span', { class: 'vdd-meta-summary-title' }, t('Advanced', 'Erweitert')), h('span', { class: 'vdd-hint' }, ` – ${summaryParts.join(', ')}`)), advGrid);
    if (form.itemType || form.classes.length) advanced.open = true;

    // Schemas of the document that are hidden here, and schemas to include (SCH-003).
    const schemaRows = h('div', { class: 'vdd-meta-schemas' });
    for (const p of hiddenGroups) {
      const show = h('button', { type: 'button' }, t('Show fields', 'Felder anzeigen'));
      const row = h('div', { class: 'vdd-meta-schema' }, h('span', {}, label(t, SCHEMA_LABELS, p, p), h('span', { class: 'vdd-hint' }, ` ${p}`)), show);
      show.addEventListener('click', () => {
        const sec = schemaSection(p);
        body.insertBefore(sec, general);
        row.remove();
        (sec.querySelector('input, select, textarea, button[role="radio"]') as HTMLElement | null)?.focus();
      });
      schemaRows.append(row);
    }
    for (const s of form.schemas.filter((x) => !x.declared && !byPrefix.has(x.prefix))) {
      const use = h('button', { type: 'button' }, t('Include', 'Einbinden'));
      use.title = s.namespace;
      use.addEventListener('click', async () => {
        close();
        await run(ctx, rpc.call<Plan>('vdd/planDeclareSchema', { dir: f.dir, prefix: s.prefix }));
        void metaForm(ctx, f);
      });
      const row = h('div', { class: 'vdd-meta-schema' }, h('span', {}, label(t, SCHEMA_LABELS, s.prefix, s.prefix), h('span', { class: 'vdd-hint' }, ` ${s.prefix} – ${t('not yet in the document', 'noch nicht im Dokument')}`)), use);
      const link = schemaLink(s.prefix);
      if (link) row.append(link);
      schemaRows.append(row);
    }
    if (schemaRows.childElementCount) advanced.append(h('div', { class: 'vdd-meta-subhead' }, t('Further schemas', 'Weitere Schemata')), schemaRows);
    body.append(advanced);

    // ------------------------------------------------------------ save
    const save = async () => {
      const fields: Record<string, unknown> = {};
      for (const fd of form.fields) {
        const read = inputs.get(fd.key);
        if (fd.complex || !read) continue;
        const v = read();
        if (v === valueText(fd.value)) continue;
        const wrong = fieldError(t, fd, v);
        if (wrong) {
          toast(wrong, true);
          return;
        }
        fields[fd.key] = fieldValue(fd, v);
      }
      const cls = classes.value.split(',').map((s) => s.trim()).filter(Boolean);
      const edit = {
        fields,
        itemType: typeSel.value !== (form.itemType ?? '') ? typeSel.value : null,
        classes: cls.join(',') !== form.classes.join(',') ? cls : null,
      };
      close();
      if (Object.keys(fields).length || edit.itemType !== null || edit.classes !== null) {
        await run(ctx, rpc.call<Plan>('vdd/planMeta', { dir: f.dir, edit }));
      }
      if (relAdd.length || relRemove.size) {
        await run(ctx, rpc.call<Plan>('vdd/planRelations', { dir: f.dir, add: relAdd.map((a) => a.raw), remove: [...relRemove] }));
      }
    };
    const saveBtn = h('button', { type: 'button', class: 'vdd-primary' }, t('Save', 'Speichern'));
    saveBtn.addEventListener('click', () => void save());
    const cancel = h('button', { type: 'button' }, t('Cancel', 'Abbrechen'));
    cancel.addEventListener('click', close);
    const closeX = h('button', { type: 'button', class: 'vdd-icon-button', 'aria-label': t('Close', 'Schließen') }, '✕');
    closeX.addEventListener('click', close);

    const kind = typeValue ? (typeName(form.types, typeValue) ?? typeValue) : null;
    const id = /\d/.test(f.alias) && f.alias !== f.name ? f.alias : null;
    const files = [form.metaFile ?? 'meta.yaml', 'relations.list'].join(' · ');
    const card = h(
      'div',
      { class: 'vdd-meta-form', role: 'dialog', 'aria-labelledby': 'vdd-meta-title' },
      h(
        'div',
        { class: 'vdd-meta-header' },
        h('div', { class: 'vdd-meta-heading' }, h('div', { class: 'vdd-meta-kicker' }, kind ? `${t('Meta data', 'Metadaten')} · ${kind}` : t('Meta data', 'Metadaten')), h('h2', { id: 'vdd-meta-title' }, id ? h('span', { class: 'vdd-meta-id' }, id) : null, f.name)),
        closeX,
      ),
      body,
      h('div', { class: 'vdd-meta-footer' }, h('span', { class: 'vdd-hint' }, `${t('Saved in', 'Gespeichert in')} ${files}`), cancel, saveBtn),
    );
    card.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
        e.preventDefault();
        void save();
      }
    });
    return card;
  });
  // The first field, not the close button, gets the focus.
  (document.querySelector('.vdd-meta-body input, .vdd-meta-body select, .vdd-meta-body textarea, .vdd-meta-body button[role="radio"]') as HTMLElement | null)?.focus();
}
