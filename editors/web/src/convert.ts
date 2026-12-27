// Conversion between the Markdown block model and ProseMirror nodes.
//
// Unchanged blocks are written back with their original text: every block
// node's JSON is remembered together with its original Markdown, so marks
// re-ordered by ProseMirror do not alter untouched content (STR-006).

import { Mark as PMMark, Node as PMNode } from 'prosemirror-model';

import { Block, BlockBody, Inline, Mark, parse, serializeBody } from './markdown';
import { schema } from './schema';

/** Original Markdown of block nodes, keyed by the node's JSON. */
export type Originals = Map<string, string>;

export function inlineToPM(content: Inline[]): PMNode[] {
  const out: PMNode[] = [];
  for (const n of content) {
    switch (n.type) {
      case 'text':
        if (n.text) out.push(schema.text(n.text, n.marks.map(markToPM)));
        break;
      case 'softbreak':
        out.push(schema.nodes.softbreak.create());
        break;
      case 'hardbreak':
        out.push(schema.nodes.hardbreak.create({ style: n.style }));
        break;
      case 'autoref':
        out.push(schema.nodes.autoref.create({ ref: n.ref }));
        break;
      case 'rawinline':
        out.push(schema.nodes.rawinline.create({ raw: n.raw }));
        break;
    }
  }
  return out;
}

function markToPM(m: Mark): PMMark {
  switch (m.type) {
    case 'link':
      return schema.marks.link.create({ form: m.form, href: m.href ?? null, ref: m.ref ?? null });
    case 'code':
      return schema.marks.code.create({ delim: m.delim });
    case 'strike':
      return schema.marks.strike.create();
    default:
      return schema.marks[m.type].create({ delim: m.delim });
  }
}

export function blockToPM(b: Block): PMNode {
  const after = b.after;
  switch (b.type) {
    case 'heading':
      return schema.nodes.heading.create({ level: b.level, attrs: b.attrs, after }, inlineToPM(b.content));
    case 'paragraph':
      return schema.nodes.paragraph.create({ after }, inlineToPM(b.content));
    case 'list':
      return schema.nodes[b.ordered ? 'ordered_list' : 'bullet_list'].create(
        { after },
        b.items.map((it) =>
          schema.nodes.list_item.create({ marker: it.marker, space: it.space }, schema.nodes.paragraph.create({}, inlineToPM(it.content))),
        ),
      );
    case 'code':
      return schema.nodes.code_block.create(
        { fence: b.fence, info: b.info, close: b.close, after },
        b.code ? schema.text(b.code) : null,
      );
    case 'refdefs':
      return schema.nodes.refdefs.create({ defs: b.defs, after });
    case 'raw':
      return schema.nodes.raw.create({ reason: b.reason, after }, b.text ? schema.text(b.text) : null);
  }
}

/** Block nodes of a Markdown fragment; records the original text of each. */
export function markdownToBlocks(src: string, originals: Originals): PMNode[] {
  const blocks = parse(src);
  const nodes = blocks.map((b) => {
    const node = blockToPM(b);
    originals.set(JSON.stringify(node.toJSON()), serializeBody(b));
    return node;
  });
  return nodes.length ? nodes : [schema.nodes.paragraph.create({ after: '\n' })];
}

function inlineFromPM(node: PMNode): Inline[] {
  const out: Inline[] = [];
  node.forEach((c) => {
    if (c.isText) {
      out.push({ type: 'text', text: c.text!, marks: c.marks.map(markFromPM) });
    } else if (c.type.name === 'softbreak') {
      out.push({ type: 'softbreak' });
    } else if (c.type.name === 'hardbreak') {
      out.push({ type: 'hardbreak', style: c.attrs.style });
    } else if (c.type.name === 'autoref') {
      out.push({ type: 'autoref', ref: c.attrs.ref });
    } else if (c.type.name === 'rawinline') {
      out.push({ type: 'rawinline', raw: c.attrs.raw });
    }
  });
  return out;
}

function markFromPM(m: PMMark): Mark {
  const out: Mark = { type: m.type.name as Mark['type'] };
  for (const [k, v] of Object.entries(m.attrs)) if (v !== null && v !== undefined) (out as any)[k] = v;
  return out;
}

function bodyFromPM(node: PMNode): BlockBody {
  switch (node.type.name) {
    case 'heading':
      return { type: 'heading', level: node.attrs.level, attrs: node.attrs.attrs, content: inlineFromPM(node) };
    case 'bullet_list':
    case 'ordered_list': {
      const ordered = node.type.name === 'ordered_list';
      const items: { marker: string; space: string; content: Inline[] }[] = [];
      node.forEach((li, _, i) => {
        // New items continue the numbering/marker style of the list.
        const prev = items[i - 1];
        let marker: string = li.attrs.marker;
        if (prev && ordered && li.attrs.marker === '-') {
          const m = /^(\d+)([.)])$/.exec(prev.marker);
          marker = m ? `${Number(m[1]) + 1}${m[2]}` : '1.';
        } else if (ordered && marker === '-') {
          marker = '1.';
        } else if (prev && !ordered) {
          marker = prev.marker;
        }
        items.push({ marker, space: li.attrs.space, content: inlineFromPM(li.firstChild!) });
      });
      return { type: 'list', ordered, items };
    }
    case 'code_block':
      return { type: 'code', fence: node.attrs.fence, info: node.attrs.info, close: node.attrs.close, code: node.textContent };
    case 'refdefs':
      return { type: 'refdefs', defs: node.attrs.defs };
    case 'raw':
      return { type: 'raw', reason: node.attrs.reason, text: node.textContent };
    default:
      return { type: 'paragraph', content: inlineFromPM(node) };
  }
}

/** Markdown of an edited fragment. */
export function blocksToMarkdown(fragment: PMNode, originals: Originals): string {
  const parts: string[] = [];
  const count = fragment.childCount;
  fragment.forEach((node, _, i) => {
    const body = originals.get(JSON.stringify(node.toJSON())) ?? serializeBody(bodyFromPM(node));
    let after: string = node.attrs.after ?? '\n\n';
    const next = i + 1 < count ? fragment.child(i + 1) : null;
    if (!next) {
      after = '\n'; // a file ends with exactly one newline
    } else if (!/\n[ \t]*\n/.test(after) && (next.type.name !== 'refdefs' || !['code_block', 'heading', 'refdefs'].includes(node.type.name))) {
      // Blocks are separated by a blank line. Reference definitions may follow
      // closed blocks (code, headings, other definitions) directly; after a
      // paragraph, list or raw text they would continue it and the links not resolve.
      after = '\n\n';
    }
    parts.push(body + after);
  });
  return parts.join('');
}
