// Clipboard of the visual editor (EDT-022): copied, cut and dragged text keeps
// its formatting, also in another fragment, document or window. DocDir links
// written as references (`[text][Label]`, `[][Label]`) carry the URL of their
// definition; the paste adds the definition to the target fragment, under
// another label if the label is taken there. HTML of other programs is reduced
// to what the schema knows (schema.ts, parseDOM).
//
// dd:urn:uuid:d927c730-0ce4-42da-805a-238c4be6fe35?rel=implement

import { DOMSerializer, Fragment, Mark, Node as PMNode, Slice } from 'prosemirror-model';
import { EditorState, Plugin } from 'prosemirror-state';

import { schema } from './schema';
import type { DocLink } from './types';

interface Def {
  label: string;
  url: string;
  space: string;
}

/** Speaking names of a link's target, shown before the model is refreshed. */
export interface TargetInfo {
  name: string | null;
  label: string | null;
}

export interface ClipboardOptions {
  /** Links of fragment `index` in the document model. */
  links(index: number): DocLink[];
  /** A definition was added to fragment `index` by a paste. */
  added(index: number, label: string, url: string, info: TargetInfo): void;
}

const URL_OK = /^(dd:|docdir:|https?:|mailto:)[^\s<>]+$/i;
const LABEL_OK = /^[^[\]\n]+$/;

function defsOf(fragment: PMNode): Def[] {
  const out: Def[] = [];
  fragment.forEach((b) => {
    if (b.type === schema.nodes.refdefs) out.push(...(b.attrs.defs as Def[]));
  });
  return out;
}

const findDef = (defs: Def[], label: string) => defs.find((d) => d.label.toLowerCase() === label.toLowerCase());

/** Labels a fragment refers to (links and automatic labels). */
function usedLabels(fragment: PMNode): Set<string> {
  const out = new Set<string>();
  fragment.descendants((n) => {
    if (n.type === schema.nodes.autoref) out.add(n.attrs.ref);
    for (const m of n.marks) if (m.type === schema.marks.link && m.attrs.ref) out.add(m.attrs.ref);
  });
  return out;
}

const PHRASE = ['strong', 'em', 'strike'];

/** `<b>word </b>` → bold without the space: `**word **` is no Markdown. */
function trimMarks(f: Fragment): Fragment {
  const out: PMNode[] = [];
  f.forEach((n, _, i) => {
    if (!n.isText) {
      out.push(n.copy(trimMarks(n.content)));
      return;
    }
    const has = (o: PMNode | null, m: Mark) => !!o && o.marks.some((x) => x.type === m.type);
    const drop = (o: PMNode | null) => n.marks.filter((m) => !PHRASE.includes(m.type.name) || has(o, m));
    const text = n.text!;
    const lead = /^\s*/.exec(text)![0];
    const rest = text.slice(lead.length);
    const trail = /\s*$/.exec(rest)![0];
    const core = rest.slice(0, rest.length - trail.length);
    const before = i > 0 ? f.child(i - 1) : null;
    const after = i + 1 < f.childCount ? f.child(i + 1) : null;
    if (lead) out.push(schema.text(lead, drop(before)));
    if (core) out.push(schema.text(core, n.marks));
    if (trail) out.push(schema.text(trail, drop(after)));
  });
  return Fragment.fromArray(out);
}

/** Blocks without their fragments: a paste never creates or replaces fragments. */
function unwrap(slice: Slice): Slice {
  if (slice.content.firstChild?.type !== schema.nodes.fragment) return new Slice(trimMarks(slice.content), slice.openStart, slice.openEnd);
  const blocks: PMNode[] = [];
  slice.content.forEach((f) => f.forEach((b) => {
    if (b.type !== schema.nodes.foreign && b.type !== schema.nodes.refdefs) blocks.push(b);
  }));
  const first = slice.content.firstChild.firstChild;
  const last = slice.content.lastChild!.lastChild;
  const openStart = blocks.length && blocks[0] === first ? Math.max(0, slice.openStart - 1) : 0;
  const openEnd = blocks.length && blocks[blocks.length - 1] === last ? Math.max(0, slice.openEnd - 1) : 0;
  return new Slice(trimMarks(Fragment.fromArray(blocks)), openStart, openEnd);
}

export function clipboard(o: ClipboardOptions): Plugin {
  /** Definitions of the HTML being pasted. */
  let pending = new Map<string, { url: string; info: TargetInfo }>();
  let copying: EditorState | null = null;
  const base = DOMSerializer.fromSchema(schema);

  /** Adds link targets and readable labels to the copied HTML. */
  class Serializer extends DOMSerializer {
    serializeFragment(fragment: Fragment, options?: { document?: Document }, target?: HTMLElement | DocumentFragment) {
      const dom = super.serializeFragment(fragment, options, target);
      if (target || !copying) return dom;
      const current = copying.selection.$from.index(0);
      dom.querySelectorAll<HTMLElement>('.vdd-link, .vdd-autoref').forEach((a) => {
        const section = a.closest('[data-index]');
        const index = section ? Number(section.getAttribute('data-index')) : current;
        const ref = a.getAttribute('data-ref');
        const href = a.getAttribute('data-href') || (ref ? findDef(defsOf(copying!.doc.child(index)), ref)?.url : '') || '';
        const link = ref ? o.links(index).find((l) => l.label?.toLowerCase() === ref.toLowerCase()) : undefined;
        if (ref && href) a.setAttribute('data-url', href);
        if (link?.targetName) a.setAttribute('data-name', link.targetName);
        if (link?.targetLabel) a.setAttribute('data-label', link.targetLabel);
        if (a.classList.contains('vdd-autoref')) a.textContent = link?.targetLabel ?? link?.targetName ?? ref;
        if (/^(https?|mailto):/i.test(href)) a.setAttribute('href', href);
      });
      return dom;
    }
  }

  return new Plugin({
    view(view) {
      copying = view.state;
      return { update: () => (copying = view.state), destroy: () => (copying = null) };
    },
    props: {
      clipboardSerializer: new Serializer(base.nodes, base.marks),
      transformPasted: unwrap,
      transformPastedHTML(html, view) {
        pending = new Map();
        if (!html.includes('data-url')) return html;
        const doc = new DOMParser().parseFromString(html, 'text/html');
        const defs = defsOf(view.state.doc.child(view.state.selection.$from.index(0)));
        const renamed = new Map<string, string>();
        doc.querySelectorAll('[data-ref][data-url]').forEach((a) => {
          const ref = a.getAttribute('data-ref')!;
          const url = a.getAttribute('data-url')!;
          if (!LABEL_OK.test(ref) || !URL_OK.test(url)) return;
          const key = `${ref.toLowerCase()} ${url}`;
          let label = renamed.get(key);
          if (!label) {
            // Free, or already defined with the same target.
            const usable = (l: string) => (findDef(defs, l)?.url ?? pending.get(l.toLowerCase())?.url ?? url) === url;
            label = ref;
            for (let n = 2; !usable(label); n++) label = `${ref}${n}`;
            renamed.set(key, label);
            pending.set(label.toLowerCase(), { url, info: { name: a.getAttribute('data-name'), label: a.getAttribute('data-label') } });
          }
          if (label !== ref) {
            a.setAttribute('data-ref', label);
            // `[Label][]` and `[Label]` name the label by their text.
            if (a.classList.contains('vdd-link')) a.setAttribute('data-form', 'full');
          }
        });
        return doc.body.innerHTML;
      },
    },
    appendTransaction(trs, old, state) {
      const event = trs.map((tr) => tr.getMeta('uiEvent')).find((e) => e === 'paste' || e === 'drop');
      if (!event || !trs.some((tr) => tr.docChanged)) return null;
      const index = state.selection.$from.index(0);
      const fragment = state.doc.child(index);
      if (!fragment.attrs.md) return null;
      const defs = defsOf(fragment);
      // Text dragged within the window has no HTML: definitions of its fragment.
      const from = old.selection.$from.index(0);
      const source = event === 'drop' ? defsOf(old.doc.child(from)) : [];
      const add: Def[] = [];
      for (const label of usedLabels(fragment)) {
        if (findDef(defs, label)) continue;
        const p = pending.get(label.toLowerCase());
        const url = p?.url ?? findDef(source, label)?.url;
        if (!url) continue;
        add.push({ label, url, space: ' ' });
        const link = o.links(from).find((l) => l.label?.toLowerCase() === label.toLowerCase());
        o.added(index, label, url, p?.info ?? { name: link?.targetName ?? null, label: link?.targetLabel ?? null });
      }
      pending = new Map();
      return add.length ? addDefs(state.tr, index, add) : null;
    },
  });
}

/** Adds reference definitions to fragment `index`: to its last block of them or as a new one. */
export function addDefs(tr: EditorState['tr'], index: number, add: Def[]): EditorState['tr'] {
  let start = 0;
  for (let i = 0; i < index; i++) start += tr.doc.child(i).nodeSize;
  const fragment = tr.doc.child(index);
  let at = -1;
  fragment.forEach((b, offset) => {
    if (b.type === schema.nodes.refdefs) at = start + 1 + offset;
  });
  if (at < 0) return tr.insert(start + fragment.nodeSize - 1, schema.nodes.refdefs.create({ defs: add, after: '\n' }));
  const attrs = tr.doc.nodeAt(at)!.attrs;
  return tr.setNodeMarkup(at, undefined, { ...attrs, defs: [...attrs.defs, ...add] });
}
