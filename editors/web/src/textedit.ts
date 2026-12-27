// Editor for the text of one element outside of the document, used by the
// comparison (COL-004): formatted Markdown or the source.

import { baseKeymap } from 'prosemirror-commands';
import { history, undo } from 'prosemirror-history';
import { keymap } from 'prosemirror-keymap';
import { EditorState, TextSelection } from 'prosemirror-state';
import { EditorView } from 'prosemirror-view';

import { clipboard } from './clipboard';
import { blocksToMarkdown, markdownToBlocks, Originals } from './convert';
import { h } from './dialog';
import { listTyping } from './lists';
import { schema } from './schema';
import { textKeymap } from './textkeys';
import type { DocLink } from './types';

/** A place in rendered text: the text of its paragraph and the characters before it, without blanks. */
export interface Caret {
  block: string;
  before: number;
}

const dense = (s: string) => s.replace(/\s+/g, '');

/** The place at a point of the window; null if there is no text. */
export function caretAt(x: number, y: number): Caret | null {
  const range = document.caretRangeFromPoint?.(x, y);
  const node = range?.startContainer;
  const block = (node?.nodeType === 3 ? node.parentElement : null)?.closest('p, li, h1, h2, h3, h4, h5, h6');
  if (!range || !block) return null;
  const before = document.createRange();
  before.setStart(block, 0);
  before.setEnd(range.startContainer, range.startOffset);
  return { block: dense(block.textContent ?? ''), before: dense(before.toString()).length };
}

export interface TextEditor {
  dom: HTMLElement;
  /** Places the cursor at `at` (else at the end) and returns its height in the window. */
  focus(at?: Caret | null): number | null;
  /** The edited text; equal to the original one if nothing was changed. */
  text(): string;
  destroy(): void;
}

export function sourceEditor(text: string): TextEditor {
  const area = h('textarea', { class: 'vdd-textarea', spellcheck: 'true' });
  area.value = text;
  const fit = () => {
    area.style.height = 'auto';
    area.style.height = `${area.scrollHeight + 4}px`;
  };
  area.addEventListener('input', fit);
  return {
    dom: area,
    focus: () => {
      fit();
      area.focus({ preventScroll: true });
      return null;
    },
    text: () => (area.value && !area.value.endsWith('\n') ? `${area.value}\n` : area.value),
    destroy: () => {},
  };
}

/** `links`: targets of the text, for the labels of `[][ref]` links; `save` runs on Mod-s. */
export function markdownEditor(text: string, links: DocLink[], save: () => void): TextEditor {
  const originals: Originals = new Map();
  const doc = schema.nodes.doc.create(null, schema.nodes.fragment.create({ index: 0, md: true }, markdownToBlocks(text, originals)));
  const box = h('div', { class: 'vdd-compare-edit' });
  const atom = (dom: HTMLElement) => ({ dom, ignoreMutation: () => true });
  const view = new EditorView(box, {
    state: EditorState.create({
      doc,
      plugins: [history(), clipboard({ links: () => links, added: () => {} }), listTyping(() => true), textKeymap({ undo }, save), keymap(baseKeymap)],
    }),
    // One fragment, as in the document: nothing may add a second one.
    dispatchTransaction(tr) {
      if (tr.doc.childCount === 1) view.updateState(view.state.apply(tr));
    },
    nodeViews: {
      autoref: (n) => {
        const l = links.find((x) => x.label?.toLowerCase() === String(n.attrs.ref).toLowerCase());
        return atom(h('span', { class: 'vdd-autoref' }, l?.targetLabel ?? l?.targetName ?? n.attrs.ref));
      },
      // Definitions of links stay as they are; the source view shows them.
      refdefs: () => atom(h('div', { class: 'vdd-compare-defs' })),
    },
  });
  return {
    dom: box,
    focus: (at) => {
      let pos = -1;
      if (at) {
        view.state.doc.descendants((n, start) => {
          if (pos >= 0 || !n.isTextblock || dense(n.textContent) !== at.block) return pos < 0;
          pos = start + 1;
          let left = at.before;
          n.descendants((c, off) => {
            if (!c.isText || left <= 0) return;
            let i = 0;
            for (; i < c.text!.length && left > 0; i++) if (/\S/.test(c.text![i])) left--;
            pos = start + 1 + off + i;
          });
          return false;
        });
      }
      view.dispatch(view.state.tr.setSelection(pos < 0 ? TextSelection.atEnd(view.state.doc) : TextSelection.create(view.state.doc, pos)));
      view.dom.focus({ preventScroll: true });
      view.focus();
      return pos < 0 ? null : view.coordsAtPos(pos).top;
    },
    text: () => (view.state.doc.eq(doc) ? text : blocksToMarkdown(view.state.doc.firstChild!, originals)),
    destroy: () => view.destroy(),
  };
}
