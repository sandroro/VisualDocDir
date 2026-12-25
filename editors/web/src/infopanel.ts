// Info panel (EDT-023): meta data, relations and comments of the fragment at
// the cursor, edited in place. Every change is a plan of its own; the areas
// are placed by the layout (layout.ts).
// dd:urn:uuid:222a9706-8029-4629-acd2-51c04af25aaa?rel=implement

import { h, toast } from './dialog';
import type { Ctx } from './features';
import * as features from './features';
import { FormField, fieldControl, fieldError, fieldLabel, fieldValue, MetaForm, metaForm, relLabel, shortFields, valueText } from './metaform';
import { commentInfo, commentLevel, CommentLevel } from './nav';
import { pickTarget } from './picker';
import * as rpc from './rpc';
import { Plan, tryRun } from './structure';
import type { DocAnnotation, DocFragment, DocLink } from './types';

export interface InfoContext {
  ctx: Ctx;
  /** Goes to the target of a relation of the fragment. */
  follow(l: DocLink): void;
  /** Goes to the fragment an incoming relation comes from. */
  openSource(l: DocFragment['incomingLinks'][number]): void;
  /** Number shown in the title of an area. */
  count(area: 'relations' | 'comments', n: number, level?: CommentLevel): void;
  /** Whether the meta data can be seen (they are loaded on demand). */
  metaVisible(): boolean;
}

/** Wait after the last cursor movement before the meta data are loaded. */
const META_DELAY = 120;

export class InfoPanel {
  readonly meta = h('div', { class: 'vdd-info vdd-info-meta' });
  readonly relations = h('div', { class: 'vdd-info vdd-info-relations' });
  readonly comments = h('div', { class: 'vdd-info vdd-info-comments' });
  private f: DocFragment | null = null;
  /** Fragment and form shown in the meta area. */
  private shownMeta = '';
  private request = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;
  /** Text of new comments by fragment, kept while the cursor is elsewhere. */
  private readonly drafts = new Map<string, string>();
  /** Comment being edited: directory and text. */
  private editing: { dir: string; text: string } | null = null;
  /** Changes run one after the other: each plan needs the files of the last one. */
  private queue: Promise<unknown> = Promise.resolve();

  constructor(private readonly ic: InfoContext) {}

  private get t(): Ctx['t'] {
    return this.ic.ctx.t;
  }

  /** Shows fragment `f`; also after the model was refreshed. */
  show(f: DocFragment): void {
    if (this.f === f) return;
    const moved = this.f?.dir !== f.dir;
    if (moved) {
      // Text in a field belongs to the fragment that is left.
      const active = document.activeElement as HTMLElement | null;
      if (active?.closest('.vdd-info')) active.blur();
      this.editing = null;
    }
    this.f = f;
    this.drawRelations();
    this.drawComments();
    if (moved) {
      this.shownMeta = '';
      this.meta.inert = true;
      this.meta.classList.add('vdd-info-stale');
    }
    this.loadMeta(moved ? META_DELAY : 0);
  }

  /** The meta area became visible. */
  shown(): void {
    if (this.f && !this.shownMeta && this.ic.metaVisible()) this.loadMeta(0);
  }

  /** Imported content and `fragment.yaml` are not edited here (IMP-004, STR-009). */
  private readOnly(f: DocFragment): string | null {
    if (f.imported) return this.t('Imported – read only.', 'Importiert – nur lesbar.');
    if (f.yamlSource) return this.t('Defined in fragment.yaml – edit it there.', 'Definiert in fragment.yaml – dort bearbeiten.');
    return null;
  }

  /** Executes one change of fragment `dir`. The cursor and the focus stay where they are. */
  private change(plan: () => Promise<Plan>, message: string): Promise<boolean> {
    const next = this.queue.then(() => tryRun(this.ic.ctx, plan().then((p) => ({ ...p, focus: null })), message));
    this.queue = next;
    return next;
  }

  // ---------------------------------------------------------------- meta

  private loadMeta(delay: number): void {
    clearTimeout(this.timer);
    const id = ++this.request;
    if (!this.ic.metaVisible()) {
      this.shownMeta = '';
      return;
    }
    this.timer = setTimeout(async () => {
      const f = this.f!;
      try {
        const form = await rpc.call<MetaForm>('vdd/metaForm', { dir: f.dir });
        if (id === this.request) this.drawMeta(f, form);
      } catch (e) {
        if (id !== this.request) return;
        this.meta.replaceChildren(h('div', { class: 'vdd-hint' }, (e as Error).message));
        this.meta.classList.remove('vdd-info-stale');
        this.meta.inert = false;
      }
    }, delay);
  }

  private drawMeta(f: DocFragment, form: MetaForm): void {
    this.meta.inert = false;
    this.meta.classList.remove('vdd-info-stale');
    const reason = this.readOnly(f);
    const state = JSON.stringify([f.dir, reason, form]);
    if (state === this.shownMeta) return;
    this.shownMeta = state;
    keepFocus(this.meta, () => {
      this.meta.textContent = '';
      if (reason) this.meta.append(h('div', { class: 'vdd-hint' }, reason));
      const grid = h('div', { class: 'vdd-meta-grid' });
      if (reason) grid.inert = true;
      for (const fd of shortFields(form)) this.addField(grid, f, form, fd);
      this.meta.append(grid);
      if (reason) return;
      const all = h('button', { type: 'button', class: 'vdd-linkbutton', id: 'vdd-info-meta-all' }, this.t('All meta data…', 'Alle Metadaten…'));
      const key = features.key(this.ic.ctx, 'fragment.meta');
      if (key) all.title = key;
      all.addEventListener('click', () => void metaForm(this.ic.ctx, this.f ?? f));
      this.meta.append(all);
    });
  }

  private addField(grid: HTMLElement, f: DocFragment, form: MetaForm, fd: FormField): void {
    const { t } = this;
    const c = fieldControl(t, form, fd, 'vdd-info');
    const name = fieldLabel(t, fd.key);
    const label = h('label', { class: 'vdd-meta-label', for: c.focus.id || c.el.id }, name);
    label.title = fd.doc ? `${fd.doc}\n(${fd.key})` : fd.key;
    grid.append(label, c.el);
    let saved = c.read();
    const text = c.focus as HTMLInputElement;
    text.dataset.saved = saved;
    text.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape' || !hasUnsavedText(text)) return;
      e.preventDefault();
      e.stopPropagation();
      text.value = saved;
      text.removeAttribute('aria-invalid');
    });
    c.el.addEventListener('change', async () => {
      const value = c.read();
      if (value === saved) return;
      const wrong = fieldError(t, fd, value);
      text.setAttribute('aria-invalid', String(!!wrong));
      if (wrong) {
        toast(wrong, true);
        return;
      }
      saved = value;
      text.dataset.saved = value;
      const edit = { fields: { [fd.key]: fieldValue(fd, value) }, itemType: null, classes: null };
      const ok = await this.change(() => rpc.call<Plan>('vdd/planMeta', { dir: f.dir, edit }), t(`${name} changed.`, `${name} geändert.`));
      if (ok || this.f?.dir !== f.dir) return;
      // Refused: show what is in the file.
      this.shownMeta = '';
      this.loadMeta(0);
    });
  }

  // ----------------------------------------------------------- relations

  private drawRelations(): void {
    const { t } = this;
    const f = this.f!;
    const reason = this.readOnly(f);
    const own = f.links.filter((l) => l.kind === 'relation');
    const incoming = f.incomingLinks.filter((l) => l.kind === 'relation');
    this.ic.count('relations', own.length + incoming.length);
    const row = (rel: string | null, target: string, open: (() => void) | null, remove: HTMLElement | null) => {
      const name = open ? h('button', { type: 'button', class: 'vdd-info-target', title: target }, target) : h('span', { class: 'vdd-broken vdd-info-target' }, target);
      if (open) name.addEventListener('click', open);
      return h('div', { class: 'vdd-info-relation' }, h('span', { class: 'vdd-meta-chip' }, relLabel(t, rel)), name, remove);
    };
    const add = (raw: string[], gone: string[], message: string) => void this.change(() => rpc.call<Plan>('vdd/planRelations', { dir: f.dir, add: raw, remove: gone }), message);
    keepFocus(this.relations, () => {
      this.relations.textContent = '';
      for (const l of own) {
        const label = [l.targetLabel, l.targetName].filter((x, i, a) => x && a.indexOf(x) === i).join(' ') || t('Target not found', 'Ziel nicht gefunden');
        let remove: HTMLElement | null = null;
        if (!reason) {
          remove = iconButton('✕', t('Remove relation', 'Relation entfernen'));
          remove.addEventListener('click', () => add([], [l.raw], t('Relation removed.', 'Relation entfernt.')));
        }
        this.relations.append(row(l.rel, label, l.resolved ? () => this.ic.follow(l) : null, remove));
      }
      if (!own.length) this.relations.append(h('div', { class: 'vdd-hint' }, t('No relations of its own', 'Keine eigenen Relationen')));
      if (!reason) {
        const button = h('button', { type: 'button', class: 'vdd-action', id: 'vdd-info-relation-add' }, t('Add relation…', 'Relation hinzufügen…'));
        button.addEventListener('click', async () => {
          const picked = await pickTarget(t);
          if (picked?.target.urn) add([`dd:${picked.target.urn}${picked.rel ? `?rel=${picked.rel}` : ''}`], [], t('Relation added.', 'Relation hinzugefügt.'));
        });
        this.relations.append(button);
      }
      if (!incoming.length) return;
      this.relations.append(h('div', { class: 'vdd-meta-incoming-head' }, t('Incoming', 'Eingehend')));
      for (const l of incoming) {
        const doc = l.fromDocument && !l.sameArticle && !l.fromName.includes(l.fromDocument) ? ` · ${l.fromDocument}` : '';
        this.relations.append(row(l.rel, `${l.fromName}${doc}`, () => this.ic.openSource(l), null));
      }
    });
  }

  // ------------------------------------------------------------ comments

  private drawComments(): void {
    const { t } = this;
    const f = this.f!;
    const reason = this.readOnly(f);
    const levels = f.annotations.map((a) => commentLevel(a.severity));
    this.ic.count('comments', levels.length, (['error', 'warning'] as const).find((l) => levels.includes(l)));
    if (this.editing && !f.annotations.some((a) => a.dir === this.editing!.dir)) this.editing = null;
    keepFocus(this.comments, () => {
      this.comments.textContent = '';
      for (const a of f.annotations) this.comments.append(this.editing?.dir === a.dir ? this.commentEditor(a) : this.comment(a, !!reason));
      if (!f.annotations.length) this.comments.append(h('div', { class: 'vdd-hint' }, t('No comments', 'Keine Kommentare')));
      if (reason) return;
      const area = h('textarea', { id: 'vdd-info-comment-new', rows: '2', placeholder: t('Write a comment', 'Kommentar schreiben'), 'aria-label': t('New comment', 'Neuer Kommentar') });
      area.value = this.drafts.get(f.dir) ?? '';
      area.dataset.saved = '';
      area.addEventListener('input', () => this.drafts.set(f.dir, area.value));
      const add = async () => {
        const text = area.value.trim();
        if (!text) {
          area.focus();
          return;
        }
        this.drafts.delete(f.dir);
        area.value = '';
        if (await this.change(() => rpc.call<Plan>('vdd/planAnnotation', { dir: f.dir, text, itemLevel: false }), t('Comment added.', 'Kommentar hinzugefügt.'))) return;
        // Refused: do not lose the text.
        this.drafts.set(f.dir, text);
        if (this.f?.dir === f.dir) this.drawComments();
      };
      submitKey(area, () => void add());
      const button = h('button', { type: 'button', class: 'vdd-action', id: 'vdd-info-comment-add' }, t('Add', 'Hinzufügen'));
      button.addEventListener('click', () => void add());
      this.comments.append(area, button);
    });
  }

  private comment(a: DocAnnotation, readOnly: boolean): HTMLElement {
    const { t } = this;
    const level = commentLevel(a.severity);
    const names = { error: t('Error', 'Fehler'), warning: t('Warning', 'Warnung'), note: t('Note', 'Hinweis') };
    const head = h('div', { class: 'vdd-info-comment-head' }, h('span', { title: a.dirName }, a.severity ? `${names[level]} · ${commentInfo(t, a)}` : commentInfo(t, a)));
    if (!readOnly) {
      const edit = iconButton('✎', t('Edit comment', 'Kommentar bearbeiten'));
      edit.addEventListener('click', () => {
        this.editing = { dir: a.dir, text: a.text.trimEnd() };
        this.drawComments();
        this.comments.querySelector<HTMLElement>('#vdd-info-comment-edit')?.focus();
      });
      const del = iconButton('✕', t('Delete comment', 'Kommentar löschen'));
      del.addEventListener('click', () => void this.change(async () => features.filesPlan([], [a.dir]), t('Comment deleted.', 'Kommentar gelöscht.')));
      head.append(edit, del);
    }
    return h('div', { class: `vdd-info-comment vdd-sev-${level}` }, head, h('div', { class: 'vdd-info-comment-text' }, a.text.trim() || t('(no text)', '(ohne Text)')));
  }

  private commentEditor(a: DocAnnotation): HTMLElement {
    const { t } = this;
    const area = h('textarea', { id: 'vdd-info-comment-edit', rows: '4', 'aria-label': t('Comment', 'Kommentar') });
    area.value = this.editing!.text;
    area.dataset.saved = a.text.trimEnd();
    area.addEventListener('input', () => {
      if (this.editing?.dir === a.dir) this.editing.text = area.value;
    });
    const finish = () => {
      this.editing = null;
      this.drawComments();
    };
    const save = async () => {
      const text = area.value.trim();
      if (!text || text === a.text.trim()) {
        finish();
        return;
      }
      if (await this.change(async () => features.filesPlan([[features.join(a.dir, a.file ?? 'text.md'), `${text}\n`]]), t('Comment changed.', 'Kommentar geändert.'))) finish();
    };
    submitKey(area, () => void save());
    area.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      finish();
    });
    const ok = h('button', { type: 'button', class: 'vdd-action' }, t('Save', 'Speichern'));
    ok.addEventListener('click', () => void save());
    const cancel = h('button', { type: 'button', class: 'vdd-action' }, t('Cancel', 'Abbrechen'));
    cancel.addEventListener('click', finish);
    return h('div', { class: `vdd-info-comment vdd-sev-${commentLevel(a.severity)}` }, area, ok, cancel);
  }
}

/** Whether `e` holds text that is not saved yet: undo then works in the field. */
export function hasUnsavedText(e: Element | null): boolean {
  return (e instanceof HTMLInputElement || e instanceof HTMLTextAreaElement) && e.dataset.saved !== undefined && e.value !== e.dataset.saved;
}

function iconButton(icon: string, label: string): HTMLElement {
  return h('button', { type: 'button', class: 'vdd-icon-button', title: label, 'aria-label': label }, icon);
}

function submitKey(area: HTMLTextAreaElement, run: () => void): void {
  area.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter' || !(e.ctrlKey || e.metaKey)) return;
    e.preventDefault();
    run();
  });
}

/** Redraws an area; the focused control keeps focus, unsaved text and cursor. */
function keepFocus(area: HTMLElement, draw: () => void): void {
  const controls = () => Array.from(area.querySelectorAll<HTMLElement>('button, input, select, textarea'));
  const old = document.activeElement as HTMLInputElement | null;
  const at = old ? controls().indexOf(old) : -1;
  const text = hasUnsavedText(old) ? { value: old!.value, from: old!.selectionStart, to: old!.selectionEnd } : null;
  draw();
  if (at < 0) return;
  // Without an id by position: after a removed row its successor.
  const now = controls();
  const target = (now.find((e) => old!.id && e.id === old!.id) ?? now[Math.min(at, now.length - 1)]) as HTMLInputElement | undefined;
  target?.focus({ preventScroll: true });
  if (!text || !target || target.id !== old!.id) return;
  target.value = text.value;
  target.setSelectionRange?.(text.from, text.to);
}
