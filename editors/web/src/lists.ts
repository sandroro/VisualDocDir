// Bulleted and numbered lists in the visual editor (EDT-021): toggle from the
// toolbar or by shortcut, and Markdown-style typing ("- ", "1. ") at the
// start of a paragraph. Lists are flat (one paragraph per item), as DocDir's
// Markdown lists are edited visually; nested lists stay source.
//
// dd:urn:uuid:b9bed460-ecdb-41d3-b270-417c5d3b71f4?rel=implement

import { Fragment, Node as PMNode, NodeType } from 'prosemirror-model';
import { Command, EditorState, Plugin, TextSelection, Transaction } from 'prosemirror-state';

import { schema } from './schema';

/** Depth of the blocks of a fragment: doc (0) → fragment (1) → block (2). */
const BLOCK = 2;

/** The list (bullet or ordered) around the selection start, with its position. */
function listAround(state: EditorState): { node: PMNode; pos: number } | null {
  const $from = state.selection.$from;
  if ($from.depth < BLOCK + 2) return null;
  const node = $from.node(BLOCK);
  if (node.type !== schema.nodes.bullet_list && node.type !== schema.nodes.ordered_list) return null;
  return { node, pos: $from.before(BLOCK) };
}

/** Whether the selection is inside a list of `type` (toolbar state). */
export function inList(state: EditorState, type: NodeType): boolean {
  return listAround(state)?.node.type === type;
}

/** List items with fresh markers: the serializer numbers new items itself. */
function items(paragraphs: PMNode[]): PMNode[] {
  return paragraphs.map((p) => schema.nodes.list_item.create({ marker: '-', space: ' ' }, schema.nodes.paragraph.create({}, p.content)));
}

/**
 * Turns the selected paragraphs into a list of `type`, changes the kind of
 * the list around the cursor, or turns the selected items of such a list
 * back into paragraphs.
 */
export function toggleList(type: NodeType): Command {
  return (state, dispatch) => {
    const { $from, $to } = state.selection;
    if ($from.depth < BLOCK || $from.node(1) !== $to.node(1)) return false;
    const list = listAround(state);
    if (list && $to.depth >= BLOCK + 2 && $to.before(BLOCK) === list.pos) {
      const after = list.node.attrs.after;
      if (list.node.type !== type) {
        // Other kind: same items, markers restart in the new style.
        if (dispatch) {
          // Changed in place, so the selection stays where it is.
          const tr = state.tr.setNodeMarkup(list.pos, type, { after });
          list.node.forEach((li, off) => {
            tr.setNodeMarkup(list.pos + 1 + off, undefined, { ...li.attrs, marker: '-' });
          });
          dispatch(tr.scrollIntoView());
        }
        return true;
      }
      // Same kind: the selected items become paragraphs again.
      const first = $from.index(BLOCK);
      const last = $to.index(BLOCK);
      const all = paragraphsOf(list.node);
      const parts: PMNode[] = [];
      if (first > 0) parts.push(type.create({ after: '\n\n' }, list.node.content.cut(0, offsetOf(list.node, first))));
      const lifted = all.slice(first, last + 1);
      lifted.forEach((p, i) => parts.push(schema.nodes.paragraph.create({ after: i === lifted.length - 1 && last === all.length - 1 ? after : '\n\n' }, p.content)));
      if (last < all.length - 1) parts.push(type.create({ after }, list.node.content.cut(offsetOf(list.node, last + 1))));
      if (dispatch) {
        const tr = state.tr.replaceWith(list.pos, list.pos + list.node.nodeSize, parts);
        // Cursor stays in the first lifted paragraph.
        const target = list.pos + parts.slice(0, first > 0 ? 1 : 0).reduce((n, p) => n + p.nodeSize, 0) + 1;
        dispatch(tr.setSelection(TextSelection.near(tr.doc.resolve(target))).scrollIntoView());
      }
      return true;
    }
    // Paragraphs of one fragment become a list.
    const frag = $from.node(1);
    const start = $from.index(1);
    const end = $to.depth >= BLOCK ? $to.index(1) : start;
    const blocks: PMNode[] = [];
    for (let i = start; i <= end; i++) blocks.push(frag.child(i));
    if (!blocks.every((b) => b.type === schema.nodes.paragraph)) return false;
    if (dispatch) {
      const from = $from.before(BLOCK);
      const to = $to.depth >= BLOCK ? $to.after(BLOCK) : $from.after(BLOCK);
      const node = type.create({ after: blocks[blocks.length - 1].attrs.after }, items(blocks));
      const tr = state.tr.replaceWith(from, to, node);
      // The selection keeps its text offsets: list, item and paragraph open
      // at +3; every item adds 2 to the paragraph before it.
      const textStart = (k: number) => from + 3 + blocks.slice(0, k).reduce((n, b) => n + b.nodeSize + 2, 0);
      const head = textStart(0) + Math.min($from.parentOffset, blocks[0].content.size);
      const last = blocks.length - 1;
      const tail = $to.depth >= BLOCK ? textStart(last) + Math.min($to.parentOffset, blocks[last].content.size) : head;
      dispatch(tr.setSelection(TextSelection.create(tr.doc, head, tail)).scrollIntoView());
    }
    return true;
  };
}

function paragraphsOf(list: PMNode): PMNode[] {
  const out: PMNode[] = [];
  list.forEach((li) => out.push(li.firstChild!));
  return out;
}

/** Offset of child `index` inside `node`. */
function offsetOf(node: PMNode, index: number): number {
  let off = 0;
  for (let i = 0; i < index; i++) off += node.child(i).nodeSize;
  return off;
}

/**
 * Markdown-style typing: "- ", "* ", "+ " or "1. " at the start of a
 * paragraph of a fragment starts a list (the marker is kept as typed).
 * `editable` says whether the fragment at the cursor is visually editable.
 */
export function listTyping(editable: (state: EditorState) => boolean): Plugin {
  return new Plugin({
    props: {
      handleTextInput(view, from, to, text) {
        if (text !== ' ' || from !== to) return false;
        const state = view.state;
        const $from = state.doc.resolve(from);
        if ($from.depth !== BLOCK || $from.parent.type !== schema.nodes.paragraph || !editable(state)) return false;
        const before = $from.parent.textBetween(0, $from.parentOffset, undefined, '￼');
        const m = /^(?:([-*+])|(\d{1,9})([.)]))$/.exec(before);
        if (!m) return false;
        const ordered = !m[1];
        const type = ordered ? schema.nodes.ordered_list : schema.nodes.bullet_list;
        const para = $from.parent;
        const content: Fragment = para.content.cut($from.parentOffset);
        const item = schema.nodes.list_item.create({ marker: before, space: ' ' }, schema.nodes.paragraph.create({}, content));
        const start = $from.before(BLOCK);
        let tr: Transaction = state.tr.replaceWith(start, start + para.nodeSize, type.create({ after: para.attrs.after }, item));
        tr = tr.setSelection(TextSelection.create(tr.doc, start + 3));
        view.dispatch(tr.scrollIntoView());
        return true;
      },
    },
  });
}
