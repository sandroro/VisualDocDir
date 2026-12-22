// ProseMirror schema of the visual editor.
//
// doc        – one article: a sequence of fragments (DocDir directories)
// fragment   – one fragment; Markdown fragments hold blocks, all others a
//              single `foreign` node rendered read-only (images, tables, …)
// blocks     – heading, paragraph, lists, code, raw source, reference definitions

// parseDOM reads the clipboard (EDT-022): the editor's own HTML without loss
// (Markdown details in `data-*`), HTML of other programs as far as it fits.

import { MarkSpec, NodeSpec, Schema } from 'prosemirror-model';

/** `data-<name>` attributes for values that differ from the default. */
function data(attrs: Record<string, unknown>, defaults: Record<string, unknown>): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [k, d] of Object.entries(defaults)) if (attrs[k] !== d && attrs[k] !== null) out[`data-${k}`] = String(attrs[k]);
  return out;
}

/** Attributes read back from `data-<name>`. */
function read(dom: HTMLElement, defaults: Record<string, unknown>): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const [k, d] of Object.entries(defaults)) out[k] = dom.getAttribute(`data-${k}`) ?? d;
  return out;
}

const CODE = { fence: '```', info: '', close: '```' };
const ITEM = { marker: '-', space: ' ' };

/** Address of a link from another program, safe inside `[text](…)`. */
function webAddress(href: string | null): string | null {
  const h = href?.trim() ?? '';
  if (!/^(https?:|mailto:|dd:|docdir:)/i.test(h)) return null;
  return h.replace(/[\s<>()]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase().padStart(2, '0')}`);
}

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
    toDOM: (n) => ['section', { class: 'vdd-fragment', 'data-index': String(n.attrs.index) }, 0],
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
    parseDOM: [{ tag: 'p' }],
    toDOM: () => ['p', 0],
  },

  heading: {
    group: 'block',
    content: 'inline*',
    defining: true,
    attrs: { level: { default: 1 }, attrs: { default: '' }, after: { default: '\n\n' } },
    parseDOM: [1, 2, 3, 4, 5, 6].map((level) => ({ tag: `h${level}`, getAttrs: (d: HTMLElement) => ({ level, ...read(d, { attrs: '' }) }) })),
    toDOM: (n) => ['h' + Math.min(6, n.attrs.level), data(n.attrs, { attrs: '' }), 0],
  },

  bullet_list: {
    group: 'block',
    content: 'list_item+',
    attrs: { after: { default: '\n\n' } },
    parseDOM: [{ tag: 'ul' }],
    toDOM: () => ['ul', 0],
  },

  ordered_list: {
    group: 'block',
    content: 'list_item+',
    attrs: { after: { default: '\n\n' } },
    parseDOM: [{ tag: 'ol' }],
    toDOM: () => ['ol', 0],
  },

  list_item: {
    content: 'paragraph',
    defining: true,
    attrs: { marker: { default: '-' }, space: { default: ' ' } },
    parseDOM: [{ tag: 'li', getAttrs: (d) => read(d, ITEM) }],
    toDOM: (n) => ['li', data(n.attrs, ITEM), 0],
  },

  code_block: {
    group: 'block',
    content: 'text*',
    marks: '',
    code: true,
    defining: true,
    attrs: { fence: { default: '```' }, info: { default: '' }, close: { default: '```' }, after: { default: '\n\n' } },
    parseDOM: [{ tag: 'pre', preserveWhitespace: 'full', getAttrs: (d) => read(d, CODE) }],
    toDOM: (n) => ['pre', { class: 'vdd-code', ...data(n.attrs, CODE) }, ['code', 0]],
  },

  /** Markdown the editor cannot represent: edited as source text. */
  raw: {
    group: 'block',
    content: 'text*',
    marks: '',
    code: true,
    attrs: { reason: { default: 'unsupported' }, after: { default: '\n\n' } },
    parseDOM: [{ tag: 'pre.vdd-raw', priority: 60, preserveWhitespace: 'full', getAttrs: (d) => read(d, { reason: 'unsupported' }) }],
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
    parseDOM: [{ tag: 'span.vdd-softbreak' }],
    toDOM: () => ['span', { class: 'vdd-softbreak' }, ' '],
  },

  hardbreak: {
    group: 'inline',
    inline: true,
    selectable: false,
    attrs: { style: { default: '  ' } },
    parseDOM: [{ tag: 'br', getAttrs: (d) => read(d, { style: '  ' }) }],
    toDOM: (n) => ['br', data(n.attrs, { style: '  ' })],
  },

  /** `[][ref]` – DocDir labels it automatically (e.g. "§ 3.5"). */
  autoref: {
    group: 'inline',
    inline: true,
    atom: true,
    attrs: { ref: { default: '' } },
    parseDOM: [{ tag: 'span.vdd-autoref', getAttrs: (d) => (d.getAttribute('data-ref') ? { ref: d.getAttribute('data-ref') } : false) }],
    toDOM: (n) => ['span', { class: 'vdd-autoref', 'data-ref': n.attrs.ref }, n.attrs.ref],
  },

  rawinline: {
    group: 'inline',
    inline: true,
    atom: true,
    attrs: { raw: { default: '' } },
    parseDOM: [{ tag: 'code.vdd-rawinline', priority: 60, getAttrs: (d) => ({ raw: d.textContent ?? '' }) }],
    toDOM: (n) => ['code', { class: 'vdd-rawinline' }, n.attrs.raw],
  },
};

// Order = nesting order outer → inner (matches MARK_ORDER in markdown.ts).
const marks: Record<string, MarkSpec> = {
  link: {
    attrs: { form: { default: 'inline' }, href: { default: null }, ref: { default: null } },
    inclusive: false,
    parseDOM: [
      {
        tag: 'a.vdd-link',
        priority: 60,
        getAttrs: (d) => {
          const [ref, href] = [d.getAttribute('data-ref') || null, d.getAttribute('data-href') || null];
          return ref || href ? { form: d.getAttribute('data-form') ?? (ref ? 'full' : 'inline'), ref, href } : false;
        },
      },
      {
        tag: 'a[href]',
        getAttrs: (d) => {
          const href = webAddress(d.getAttribute('href'));
          return href ? { form: 'inline', href, ref: null } : false;
        },
      },
    ],
    toDOM: (m) => ['a', { class: 'vdd-link', 'data-form': m.attrs.form, 'data-ref': m.attrs.ref ?? '', 'data-href': m.attrs.href ?? '' }, 0],
  },
  strike: { attrs: { delim: { default: '~~' } }, parseDOM: [{ tag: 's' }, { tag: 'del' }, { tag: 'strike' }], toDOM: () => ['s', 0] },
  strong: {
    attrs: { delim: { default: '**' } },
    // Google Docs wraps everything in <b style="font-weight:normal">.
    parseDOM: [
      { tag: 'strong', getAttrs: (d) => read(d, { delim: '**' }) },
      { tag: 'b', getAttrs: (d) => (/^(normal|400)$/.test(d.style.fontWeight) ? false : null) },
    ],
    toDOM: (m) => ['strong', data(m.attrs, { delim: '**' }), 0],
  },
  em: { attrs: { delim: { default: '*' } }, parseDOM: [{ tag: 'em', getAttrs: (d) => read(d, { delim: '*' }) }, { tag: 'i' }], toDOM: (m) => ['em', data(m.attrs, { delim: '*' }), 0] },
  code: {
    attrs: { delim: { default: '`' } },
    parseDOM: [
      {
        tag: 'code',
        getAttrs: (d) => {
          // A longer fence than any run of backticks inside.
          const longest = Math.max(0, ...(d.textContent?.match(/`+/g) ?? []).map((r) => r.length));
          return { delim: d.getAttribute('data-delim') ?? '`'.repeat(longest + 1) };
        },
      },
    ],
    toDOM: (m) => ['code', data(m.attrs, { delim: '`' }), 0],
  },
};

export const schema = new Schema({ nodes, marks });
