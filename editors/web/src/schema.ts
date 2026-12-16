// ProseMirror schema of the visual editor.
//
// doc        – one article: a sequence of fragments (DocDir directories)
// fragment   – one fragment; Markdown fragments hold blocks, all others a
//              single `foreign` node rendered read-only (images, tables, …)
// blocks     – heading, paragraph, lists, code, raw source, reference definitions

import { MarkSpec, NodeSpec, Schema } from 'prosemirror-model';

const nodes: Record<string, NodeSpec> = {
  doc: { content: 'fragment+' },

  fragment: {
    content: 'block+ | foreign',
    isolating: true,
    defining: true,
    attrs: {
      index: { default: 0 }, // position in the document model
      md: { default: false }, // content is editable Markdown
    },
    toDOM: () => ['section', { class: 'vdd-fragment' }, 0],
  },

  foreign: {
    atom: true,
    selectable: true,
    attrs: { index: { default: 0 } },
    toDOM: () => ['div', { class: 'vdd-foreign' }],
  },

  paragraph: {
    group: 'block',
    content: 'inline*',
    attrs: { after: { default: '\n\n' } },
    toDOM: () => ['p', 0],
  },

  heading: {
    group: 'block',
    content: 'inline*',
    defining: true,
    attrs: { level: { default: 1 }, attrs: { default: '' }, after: { default: '\n\n' } },
    toDOM: (n) => ['h' + Math.min(6, n.attrs.level), 0],
  },

  bullet_list: {
    group: 'block',
    content: 'list_item+',
    attrs: { after: { default: '\n\n' } },
    toDOM: () => ['ul', 0],
  },

  ordered_list: {
    group: 'block',
    content: 'list_item+',
    attrs: { after: { default: '\n\n' } },
    toDOM: () => ['ol', 0],
  },

  list_item: {
    content: 'paragraph',
    defining: true,
    attrs: { marker: { default: '-' }, space: { default: ' ' } },
    toDOM: () => ['li', 0],
  },

  code_block: {
    group: 'block',
    content: 'text*',
    marks: '',
    code: true,
    defining: true,
    attrs: { fence: { default: '```' }, info: { default: '' }, close: { default: '```' }, after: { default: '\n\n' } },
    toDOM: () => ['pre', { class: 'vdd-code' }, ['code', 0]],
  },

  /** Markdown the editor cannot represent: edited as source text. */
  raw: {
    group: 'block',
    content: 'text*',
    marks: '',
    code: true,
    attrs: { reason: { default: 'unsupported' }, after: { default: '\n\n' } },
    toDOM: (n) => ['pre', { class: 'vdd-raw', 'data-reason': n.attrs.reason }, ['code', 0]],
  },

  /** Reference definitions `[Label]: dd:urn:…`, shown with speaking names. */
  refdefs: {
    group: 'block',
    atom: true,
    attrs: { defs: { default: [] }, after: { default: '\n' } },
    toDOM: () => ['div', { class: 'vdd-refdefs' }],
  },

  text: { group: 'inline' },

  softbreak: {
    group: 'inline',
    inline: true,
    selectable: false,
    toDOM: () => ['span', { class: 'vdd-softbreak' }, ' '],
  },

  hardbreak: {
    group: 'inline',
    inline: true,
    selectable: false,
    attrs: { style: { default: '  ' } },
    toDOM: () => ['br'],
  },

  /** `[][ref]` – DocDir labels it automatically (e.g. "§ 3.5"). */
  autoref: {
    group: 'inline',
    inline: true,
    atom: true,
    attrs: { ref: { default: '' } },
    toDOM: (n) => ['span', { class: 'vdd-autoref', 'data-ref': n.attrs.ref }, n.attrs.ref],
  },

  rawinline: {
    group: 'inline',
    inline: true,
    atom: true,
    attrs: { raw: { default: '' } },
    toDOM: (n) => ['code', { class: 'vdd-rawinline' }, n.attrs.raw],
  },
};

// Order = nesting order outer → inner (matches MARK_ORDER in markdown.ts).
const marks: Record<string, MarkSpec> = {
  link: {
    attrs: { form: { default: 'inline' }, href: { default: null }, ref: { default: null } },
    inclusive: false,
    toDOM: (m) => ['a', { class: 'vdd-link', 'data-ref': m.attrs.ref ?? '', 'data-href': m.attrs.href ?? '' }, 0],
  },
  strike: { attrs: { delim: { default: '~~' } }, toDOM: () => ['s', 0] },
  strong: { attrs: { delim: { default: '**' } }, toDOM: () => ['strong', 0] },
  em: { attrs: { delim: { default: '*' } }, toDOM: () => ['em', 0] },
  code: { attrs: { delim: { default: '`' } }, toDOM: () => ['code', 0] },
};

export const schema = new Schema({ nodes, marks });
