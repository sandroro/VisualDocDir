// Parser and serializer for the Markdown dialect of DocDir (Pandoc
// `markdown_strict` plus extensions, see doc/VDDReq "Pipeline").
//
// Guarantee (STR-006, EDT-004): every block is checked right after parsing –
// if serializing the parsed block does not reproduce its source byte for
// byte, the block is kept as a `raw` block (edited as source text). Thus an
// unchanged document always serializes to exactly its original text.

export type MarkType = 'link' | 'strong' | 'em' | 'strike' | 'code';

export interface Mark {
  type: MarkType;
  /** strong/em: delimiter (`**`, `__`, `*`, `_`); code: backtick fence. */
  delim?: string;
  /** link: `inline` [t](href), `full` [t][ref], `collapsed` [t][], `shortcut` [t]. */
  form?: 'inline' | 'full' | 'collapsed' | 'shortcut';
  href?: string;
  ref?: string;
}

export type Inline =
  | { type: 'text'; text: string; marks: Mark[] }
  | { type: 'softbreak' }
  | { type: 'hardbreak'; style: string }
  /** `[][ref]`: link without text, labelled automatically by DocDir. */
  | { type: 'autoref'; ref: string }
  /** Images, footnote references, inline HTML: kept verbatim. */
  | { type: 'rawinline'; raw: string };

export interface ListItem {
  marker: string;
  /** Spaces between marker and text. */
  space: string;
  content: Inline[];
}

export interface RefDef {
  label: string;
  url: string;
  /** Whitespace between `]:` and the URL. */
  space: string;
}

export type BlockBody =
  | { type: 'heading'; level: number; content: Inline[]; attrs: string }
  | { type: 'paragraph'; content: Inline[] }
  | { type: 'list'; ordered: boolean; items: ListItem[] }
  | { type: 'code'; fence: string; info: string; code: string; close: string }
  | { type: 'refdefs'; defs: RefDef[] }
  | { type: 'raw'; text: string; reason: RawReason };

export type RawReason =
  | 'html'
  | 'placeholder'
  | 'table'
  | 'include'
  | 'deflist'
  | 'quote'
  | 'indented'
  | 'rule'
  | 'nested-list'
  | 'blank'
  | 'unsupported';

/** A block and the exact text following it up to the next block. */
export type Block = BlockBody & { after: string };

// ---------------------------------------------------------------- blocks

const FENCE = /^(`{3,}|~{3,})(.*)$/;
const HEADING = /^(#{1,6})[ \t]+(.*?)$/;
const REFDEF = /^ {0,3}\[([^\]\n]+)\]:([ \t]*)(\S+)$/;
const LIST_ITEM = /^([-*+]|\d+[.)])( +)(\S.*)$/;
const NESTED_LIST_ITEM = /^[ \t]+([-*+]|\d+[.)])[ \t]+\S/;
const RULE = /^ {0,3}([-*_])( *\1){2,} *$/;
const TABLE_SEP = /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/;
const GRID = /^\s*\+-[-+]*\+\s*$/;
const DASHES = /^\s*-{3,}(\s+-{3,})*\s*$/;

function isBlank(l: string): boolean {
  return l.trim() === '';
}

/** Splits `src` into lines; the last element is the text after the last newline. */
function lines(src: string): string[] {
  return src.split('\n');
}

/** Parses a Markdown document into blocks; `blocks.map(text).join('')` === src. */
export function parse(src: string): Block[] {
  const ls = lines(src);
  const blocks: Block[] = [];
  let i = 0;
  // Leading blank lines.
  let lead = '';
  while (i < ls.length - 1 && isBlank(ls[i])) {
    lead += ls[i] + '\n';
    i++;
  }
  if (lead) blocks.push({ type: 'raw', text: '', reason: 'blank', after: lead });

  while (i < ls.length) {
    if (i === ls.length - 1 && ls[i] === '') break; // final newline handled by `after`
    const start = i;
    const end = blockEnd(ls, i);
    const content = ls.slice(start, end).join('\n');
    i = end;
    // Text after the block: its newline plus following blank lines.
    let after = '';
    if (i < ls.length) {
      after = '\n';
      while (i < ls.length - 1 && isBlank(ls[i])) {
        after += ls[i] + '\n';
        i++;
      }
      if (i === ls.length - 1 && ls[i] === '') i++; // reached EOF
    }
    blocks.push({ ...checked(content), after });
  }
  return blocks;
}

/** Index after the last line of the block starting at line `i`. */
export function blockEnd(ls: string[], i: number): number {
  const first = ls[i];
  const fence = FENCE.exec(first);
  if (fence) {
    const ch = fence[1][0];
    for (let j = i + 1; j < ls.length; j++) {
      const m = /^(`{3,}|~{3,})\s*$/.exec(ls[j]);
      if (m && m[1][0] === ch && m[1].length >= fence[1].length) return j + 1;
    }
    return ls.length;
  }
  if (REFDEF.test(first)) {
    let j = i + 1;
    while (j < ls.length && REFDEF.test(ls[j])) j++;
    return j;
  }
  let j = i + 1;
  while (j < ls.length && !isBlank(ls[j]) && !(j === ls.length - 1 && ls[j] === '')) {
    if (REFDEF.test(ls[j]) && !REFDEF.test(ls[j - 1])) break; // definitions start a new block
    j++;
  }
  // Indented code continues across blank lines while indented.
  return j;
}

/** Classifies a block and verifies that it round-trips; otherwise raw. */
function checked(content: string): BlockBody {
  const b = classify(content);
  if (b.type !== 'raw' && serializeBody(b) !== content) {
    return { type: 'raw', text: content, reason: 'unsupported' };
  }
  return b;
}

function raw(text: string, reason: RawReason): BlockBody {
  return { type: 'raw', text, reason };
}

/** What a block is, also if it does not round-trip. */
export function classify(content: string): BlockBody {
  const ls = content.split('\n');
  const first = ls[0];

  const fence = FENCE.exec(first);
  if (fence) {
    const info = fence[2];
    if (/include\s*=/.test(info)) return raw(content, 'include');
    const last = ls[ls.length - 1];
    if (ls.length < 2 || !/^(`{3,}|~{3,})\s*$/.test(last)) return raw(content, 'unsupported');
    return { type: 'code', fence: fence[1], info, code: ls.slice(1, -1).join('\n'), close: last };
  }
  if (REFDEF.test(first)) {
    const defs = ls.map((l) => {
      const m = REFDEF.exec(l)!;
      return { label: m[1], space: m[2], url: m[3] };
    });
    return { type: 'refdefs', defs };
  }
  if (/^\s*<div\b[^>]*data-dd-placeholder/.test(first)) return raw(content, 'placeholder');
  if (/^\s*</.test(first)) return raw(content, 'html');
  if (/^( {4}|\t)/.test(first)) return raw(content, 'indented');
  if (/^ {0,3}>/.test(first)) return raw(content, 'quote');
  if (RULE.test(first) && ls.length === 1) return raw(content, 'rule');
  if (ls.some((l) => TABLE_SEP.test(l) && l.includes('-')) && ls.some((l) => l.includes('|'))) return raw(content, 'table');
  if (GRID.test(first) || (DASHES.test(first) && ls.length > 2)) return raw(content, 'table');
  if (ls.some((l) => /^(Table)?:\s/.test(l))) return raw(content, 'table');
  if (ls.some((l) => /^[:~][ \t]/.test(l))) return raw(content, 'deflist');

  const h = HEADING.exec(first);
  if (h && ls.length === 1) {
    let text = h[2];
    let attrs = '';
    const a = /^(.*?)[ \t]+(\{[^}]*\})$/.exec(text);
    if (a) {
      text = a[1];
      attrs = a[2];
    }
    return { type: 'heading', level: h[1].length, content: parseInline(text), attrs };
  }

  if (LIST_ITEM.test(first)) {
    if (ls.some((l) => NESTED_LIST_ITEM.test(l))) return raw(content, 'nested-list');
    const ordered = /^\d/.test(first);
    const items: ListItem[] = [];
    for (const l of ls) {
      const m = LIST_ITEM.exec(l);
      if (m && /^\d/.test(m[1]) === ordered) {
        items.push({ marker: m[1], space: m[2], content: parseInline(m[3]) });
      } else if (items.length && /^ +\S/.test(l)) {
        // Continuation line: must be indented to the text column.
        const it = items[items.length - 1];
        const indent = ' '.repeat(it.marker.length + it.space.length);
        if (!l.startsWith(indent) || l[indent.length] === ' ') return raw(content, 'unsupported');
        it.content.push({ type: 'softbreak' }, ...parseInline(l.slice(indent.length)));
      } else {
        return raw(content, 'unsupported');
      }
    }
    return { type: 'list', ordered, items: items.map(mergeText) };
  }

  return { type: 'paragraph', content: mergeText({ content: parseInline(ls.join('\n')) } as ListItem).content };
}

/** Merges adjacent text runs with equal marks. */
function mergeText<T extends { content: Inline[] }>(x: T): T {
  const out: Inline[] = [];
  for (const n of x.content) {
    const last = out[out.length - 1];
    if (n.type === 'text' && last && last.type === 'text' && sameMarks(last.marks, n.marks)) {
      out[out.length - 1] = { ...last, text: last.text + n.text };
    } else {
      out.push(n);
    }
  }
  return { ...x, content: out };
}

export function sameMarks(a: Mark[], b: Mark[]): boolean {
  return a.length === b.length && a.every((m, i) => JSON.stringify(m) === JSON.stringify(b[i]));
}

// ---------------------------------------------------------------- inline

const PUNCT = '\\`*_{}[]()#+-.!<>~|"\'';

function isWordChar(c: string | undefined): boolean {
  return !!c && /[\p{L}\p{N}]/u.test(c);
}

/** Parses inline Markdown. Unknown syntax is kept as text or raw inline. */
export function parseInline(s: string, marks: Mark[] = []): Inline[] {
  const out: Inline[] = [];
  let text = '';
  const flush = () => {
    if (text) out.push({ type: 'text', text, marks });
    text = '';
  };
  let i = 0;
  while (i < s.length) {
    const c = s[i];

    if (c === '\\' && i + 1 < s.length && PUNCT.includes(s[i + 1])) {
      text += s[i + 1];
      i += 2;
      continue;
    }
    if (c === '&' && /^&lt;[\p{L}/]/u.test(s.slice(i, i + 6))) {
      text += '<';
      i += 4;
      continue;
    }
    if (c === '\n') {
      const hard = /( {2,})$/.exec(text);
      if (hard) {
        text = text.slice(0, -hard[1].length);
        flush();
        out.push({ type: 'hardbreak', style: hard[1] });
      } else {
        flush();
        out.push({ type: 'softbreak' });
      }
      i++;
      continue;
    }
    if (c === '`') {
      const run = /^`+/.exec(s.slice(i))![0];
      const close = s.indexOf(run, i + run.length);
      if (close > 0 && s[close + run.length] !== '`') {
        flush();
        out.push({ type: 'text', text: s.slice(i + run.length, close), marks: [...marks, { type: 'code', delim: run }] });
        i = close + run.length;
        continue;
      }
    }
    if (c === '!' && s[i + 1] === '[') {
      const end = linkEnd(s, i + 1);
      if (end > 0) {
        flush();
        out.push({ type: 'rawinline', raw: s.slice(i, end) });
        i = end;
        continue;
      }
    }
    if (c === '[') {
      const r = parseLink(s, i, marks);
      if (r) {
        flush();
        out.push(...r.nodes);
        i = r.end;
        continue;
      }
    }
    if (c === '<') {
      const m = /^<(\/?[A-Za-z][^>\n]*|[a-z]+:[^>\s]*)>/.exec(s.slice(i));
      if (m) {
        flush();
        out.push({ type: 'rawinline', raw: m[0] });
        i += m[0].length;
        continue;
      }
    }
    if (c === '*' || c === '_' || c === '~') {
      const r = parseEmphasis(s, i, marks);
      if (r) {
        flush();
        out.push(...r.nodes);
        i = r.end;
        continue;
      }
    }
    text += c;
    i++;
  }
  flush();
  return out;
}

/** End index (after `)` or `]`) of a link starting with `[` at `i`, or -1. */
function linkEnd(s: string, i: number): number {
  const close = matchBracket(s, i);
  if (close < 0) return -1;
  if (s[close + 1] === '(') {
    const p = s.indexOf(')', close + 2);
    return p < 0 ? -1 : p + 1;
  }
  return -1;
}

function matchBracket(s: string, i: number): number {
  let depth = 0;
  for (let j = i; j < s.length; j++) {
    if (s[j] === '\\') {
      j++;
      continue;
    }
    if (s[j] === '[') depth++;
    if (s[j] === ']') {
      depth--;
      if (depth === 0) return j;
    }
    if (s[j] === '\n' && s[j + 1] === '\n') return -1;
  }
  return -1;
}

function parseLink(s: string, i: number, marks: Mark[]): { nodes: Inline[]; end: number } | null {
  if (s[i + 1] === '^') {
    const close = s.indexOf(']', i);
    if (close < 0) return null;
    return { nodes: [{ type: 'rawinline', raw: s.slice(i, close + 1) }], end: close + 1 };
  }
  const close = matchBracket(s, i);
  if (close < 0) return null;
  const inner = s.slice(i + 1, close);
  const next = s[close + 1];
  if (next === '(') {
    const p = s.indexOf(')', close + 2);
    if (p < 0) return null;
    const href = s.slice(close + 2, p);
    if (/\s/.test(href) || inner === '') return null; // titles or empty text: keep as text (→ raw check)
    const mark: Mark = { type: 'link', form: 'inline', href };
    return { nodes: parseInline(inner, [...marks, mark]), end: p + 1 };
  }
  if (next === '[') {
    const rclose = s.indexOf(']', close + 2);
    if (rclose < 0) return null;
    const ref = s.slice(close + 2, rclose);
    if (ref.includes('\n') || ref.includes('[')) return null;
    if (inner === '') {
      if (!ref) return null;
      return { nodes: [{ type: 'autoref', ref }], end: rclose + 1 };
    }
    const mark: Mark = ref ? { type: 'link', form: 'full', ref } : { type: 'link', form: 'collapsed' };
    return { nodes: parseInline(inner, [...marks, mark]), end: rclose + 1 };
  }
  // `[text]` alone: only a link if a definition exists, which inline parsing
  // cannot know; keep it as text (DocDir documents use the explicit forms).
  return null;
}

function parseEmphasis(s: string, i: number, marks: Mark[]): { nodes: Inline[]; end: number } | null {
  const c = s[i];
  let delim: string;
  let type: MarkType;
  if (c === '~') {
    if (s[i + 1] !== '~') return null;
    delim = '~~';
    type = 'strike';
  } else if (s[i + 1] === c) {
    delim = c + c;
    type = 'strong';
  } else {
    delim = c;
    type = 'em';
  }
  // Opening delimiter must be followed by non-space; `_` must not be intraword.
  const after = s[i + delim.length];
  if (!after || /\s/.test(after) || after === c) return null;
  if (c === '_' && isWordChar(s[i - 1])) return null;
  let j = i + delim.length;
  while (j < s.length) {
    j = s.indexOf(delim, j);
    if (j < 0) return null;
    const before = s[j - 1];
    const following = s[j + delim.length];
    const closes =
      !/\s/.test(before) &&
      (delim.length === 2 || following !== c) &&
      !(c === '_' && isWordChar(following));
    if (closes && j > i + delim.length) {
      const inner = s.slice(i + delim.length, j);
      if (inner.includes('\n\n')) return null;
      return { nodes: parseInline(inner, [...marks, { type, delim }]), end: j + delim.length };
    }
    j += delim.length;
  }
  return null;
}

// ---------------------------------------------------------------- serializer

/** Serializes blocks back to Markdown. */
export function serialize(blocks: Block[]): string {
  return blocks.map((b) => serializeBody(b) + b.after).join('');
}

export function serializeBody(b: BlockBody): string {
  switch (b.type) {
    case 'raw':
      return b.text;
    case 'heading':
      return '#'.repeat(b.level) + ' ' + serializeInline(b.content) + (b.attrs ? ' ' + b.attrs : '');
    case 'paragraph':
      return serializeInline(b.content, '', true);
    case 'list':
      return b.items
        .map((it) => it.marker + it.space + serializeInline(it.content, ' '.repeat(it.marker.length + it.space.length)))
        .join('\n');
    case 'code':
      return b.fence + b.info + '\n' + (b.code === '' ? '' : b.code + '\n') + b.close;
    case 'refdefs':
      return b.defs.map((d) => `[${d.label}]:${d.space}${d.url}`).join('\n');
  }
}

/** Nesting order (outer → inner) used for content created in the editor. */
export const MARK_ORDER: MarkType[] = ['link', 'strike', 'strong', 'em', 'code'];

function openMark(m: Mark): string {
  switch (m.type) {
    case 'link':
      return '[';
    case 'strike':
      return '~~';
    case 'code':
      return m.delim ?? '`';
    default:
      return m.delim ?? (m.type === 'strong' ? '**' : '*');
  }
}

function closeMark(m: Mark): string {
  if (m.type !== 'link') return openMark(m);
  switch (m.form) {
    case 'inline':
      return `](${m.href})`;
    case 'full':
      return `][${m.ref}]`;
    case 'collapsed':
      return '][]';
    default:
      return ']';
  }
}

/** Escapes characters that would otherwise start Markdown syntax. */
function escapeText(t: string, atLineStart: boolean): string {
  let s = t.replace(/[\\`*[\]]/g, (c) => '\\' + c);
  // `\\<` is no escape for DocDir; an unknown tag would stop its build (CHK-006).
  s = s.replace(/<(?=[\p{L}/])/gu, '&lt;');
  s = s.replace(/~~/g, '\\~\\~');
  s = s.replace(/(^|[^\p{L}\p{N}])_|_(?=$|[^\p{L}\p{N}])/gu, (m) => m.replace('_', '\\_'));
  if (atLineStart) s = s.replace(/^(#{1,6} |[-+] |\d+[.)] |> )/, '\\$1');
  return s;
}

/**
 * Serializes inline content. `indent` is written after soft line breaks
 * (continuation lines of list items).
 */
export function serializeInline(content: Inline[], indent = '', paragraph = false): string {
  let out = '';
  let open: Mark[] = [];
  let lineStart = paragraph;
  const closeTo = (keep: number) => {
    while (open.length > keep) out += closeMark(open.pop()!);
  };
  for (const n of content) {
    // Marks are ordered outer → inner (parser order, or MARK_ORDER for
    // content coming from the editor).
    const marks = n.type === 'text' ? n.marks : [];
    // Line breaks continue the open marks (emphasis may span lines).
    if (n.type !== 'softbreak' && n.type !== 'hardbreak') {
      // Keep the common prefix of open marks.
      let k = 0;
      while (k < open.length && k < marks.length && JSON.stringify(open[k]) === JSON.stringify(marks[k])) k++;
      closeTo(k);
      for (const m of marks.slice(k)) {
        out += openMark(m);
        open.push(m);
      }
    }
    switch (n.type) {
      case 'text': {
        const code = marks.find((m) => m.type === 'code');
        out += code ? n.text : escapeText(n.text, lineStart);
        lineStart = false;
        break;
      }
      case 'softbreak':
        out += '\n' + indent;
        lineStart = true;
        break;
      case 'hardbreak':
        out += n.style + '\n' + indent;
        lineStart = true;
        break;
      case 'autoref':
        out += `[][${n.ref}]`;
        lineStart = false;
        break;
      case 'rawinline':
        out += n.raw;
        lineStart = false;
        break;
    }
  }
  closeTo(0);
  return out;
}
