// Markdown as DocDir reads it (Pandoc `markdown_strict` with DocDir's
// extensions), for reading only: preview (PRV-001) and comparison (COL-004).
//
// The editor (`markdown.ts`) keeps what it cannot write back byte for byte as
// source text. Here nothing is written back, so nested lists, lists after a
// heading and the like get their structure. `test/pandoc.json` holds what
// Pandoc makes of the cases.
//
// dd:urn:uuid:59846037-7494-4d35-9682-80e1eea9e0f6?rel=implement

import { Block, blockEnd, BlockBody, classify, Inline, parseInline } from './markdown';

export interface ViewItem {
  blocks: ViewBlock[];
}

export type ViewBlock =
  /** `tight`: list item without a blank line, no paragraph of its own. */
  | { type: 'paragraph'; content: Inline[]; tight: boolean }
  | { type: 'heading'; level: number; content: Inline[] }
  /** `style`: `type` of an HTML `ol`; empty for bullets. */
  | { type: 'list'; style: string; items: ViewItem[] }
  | { type: 'deflist'; entries: { term: Inline[]; defs: ViewBlock[][] }[] }
  | { type: 'table'; text: string; caption: Inline[] | null }
  | { type: 'rule' }
  /** Code, reference definitions, other tables, HTML, quotes: as the editor reads them. */
  | { type: 'block'; block: Block };

const RULE = /^ {0,3}([-*_])( *\1){2,} *$/;
const BULLET = /^( {0,3}[-+*])(?:( {1,4})(?=\S)|( )|$)/;
const ORDERED = /^( {0,3}\(?(\d+|#|[ivxlcdm]+|[IVXLCDM]+|[a-z]|[A-Z])([.)]))(?:( {1,4})(?=\S)|( )|$)/;
const DEF = /^ {0,2}[:~][ \t]+(?=\S)/;
const CAPTION = /^\s*(?:[Tt]able)?:\s+(\S.*)$/;
const QUOTE = /^ {0,3}>/;
const isBlank = (l: string) => l.trim() === '';

interface Start {
  /** Items with the same key form one list. */
  key: string;
  style: string;
  /** Column of the text; lines indented this far belong to the item. */
  indent: number;
}

function listStart(l: string): Start | null {
  if (RULE.test(l)) return null;
  const b = BULLET.exec(l);
  if (b) return { key: '-', style: '', indent: b[1].length + (b[2] ?? b[3] ?? '').length };
  const o = ORDERED.exec(l);
  if (!o) return null;
  const [, lead, n, end] = o;
  const space = o[4] ?? o[5] ?? '';
  // `A. Miller` is a name.
  if (/^[A-Z]$/.test(n) && end === '.' && space.length < 2) return null;
  const roman = /^[ivxlcdm]+$/i.test(n) && (n.length > 1 || /^i$/i.test(n));
  const style = /^[\d#]/.test(n) ? '1' : roman ? (n < 'a' ? 'I' : 'i') : n < 'a' ? 'A' : 'a';
  return { key: `${style}${lead.includes('(') ? '(' : ''}${end}`, style, indent: lead.length + space.length };
}

function heading(l: string): { level: number; text: string } | null {
  const m = /^(#{1,6})(?![#.)])[ \t]*(\S.*?)[ \t]*#*[ \t]*$/.exec(l);
  return m && { level: m[1].length, text: m[2] };
}

/** End of a closed code fence that starts at line `i`, or -1. */
function fenceEnd(ls: string[], i: number): number {
  if (!/^(`{3,}|~{3,})/.test(ls[i])) return -1;
  const end = blockEnd(ls, i);
  if (end < i + 2) return -1;
  const b = classify(ls.slice(i, end).join('\n'));
  return b.type === 'code' || (b.type === 'raw' && b.reason === 'include') ? end : -1;
}

/** Splits a list that starts at line `i` into the lines of its items. */
function listItems(ls: string[], i: number, first: Start): { items: string[][]; end: number } {
  const items: string[][] = [];
  for (let s: Start | null = first; s && s.key === first.key; s = i < ls.length ? listStart(ls[i]) : null) {
    const pad = ' '.repeat(s.indent);
    const inside = (l: string) => l.startsWith(pad);
    const item = [ls[i++].slice(s.indent)];
    // A line without indentation continues the text, unless a list begins there.
    while (i < ls.length) {
      if (isBlank(ls[i])) {
        let next = i;
        while (next < ls.length && isBlank(ls[next])) next++;
        item.push(...ls.slice(i, next).map(() => ''));
        i = next;
        if (i === ls.length || !inside(ls[i])) break;
      } else if (!inside(ls[i]) && listStart(ls[i])) break;
      item.push(inside(ls[i]) ? ls[i].slice(s.indent) : ls[i]);
      i++;
    }
    items.push(item);
  }
  return { items, end: i };
}

function list(ls: string[], i: number, first: Start): { block: ViewBlock; end: number } {
  const { items, end } = listItems(ls, i, first);
  const parsed = items.map((x) => ({ blocks: read(x, true) }));
  // A blank line after the last item alone does not make the list loose.
  const last = parsed[parsed.length - 1].blocks;
  const loose = parsed.flatMap((x) => x.blocks).filter((b) => b.type === 'paragraph' && !b.tight);
  const tail = last[last.length - 1];
  if (loose.length === 1 && tail === loose[0] && tail.type === 'paragraph') tail.tight = true;
  else if (loose.length) for (const b of parsed.flatMap((x) => x.blocks)) if (b.type === 'paragraph') b.tight = false;
  return { block: { type: 'list', style: first.style, items: parsed }, end };
}

/** Text of a paragraph; indentation of its lines has no meaning. */
const text = (ls: string[]) => parseInline(ls.map((l) => l.trimStart()).join('\n').trimEnd());

/** Line of the definition that follows the term in line `i`, or -1. */
function defAfter(ls: string[], i: number): number {
  if (isBlank(ls[i]) || DEF.test(ls[i])) return -1;
  const at = i + 1 < ls.length && isBlank(ls[i + 1]) ? i + 2 : i + 1;
  return at < ls.length && DEF.test(ls[at]) ? at : -1;
}

function deflist(ls: string[], i: number): { block: ViewBlock; end: number } {
  const entries: { term: Inline[]; defs: ViewBlock[][] }[] = [];
  let end = i;
  for (let d = defAfter(ls, i); d > 0; d = i < ls.length ? defAfter(ls, i) : -1) {
    const defs: ViewBlock[][] = [];
    const term = text([ls[i]]);
    const loose = d > i + 1;
    i = d;
    while (i < ls.length && DEF.test(ls[i])) {
      const def = [ls[i++].replace(DEF, '')];
      while (i < ls.length && !isBlank(ls[i]) && !DEF.test(ls[i])) def.push(ls[i++].replace(/^( {4}|\t)/, ''));
      end = i;
      // Indented text after blank lines still belongs to the definition.
      for (;;) {
        while (i < ls.length && isBlank(ls[i])) i++;
        if (i === ls.length || !/^( {4}|\t)/.test(ls[i])) break;
        def.push('');
        while (i < ls.length && !isBlank(ls[i]) && !DEF.test(ls[i])) def.push(ls[i++].replace(/^( {4}|\t)/, ''));
        end = i;
      }
      const body = read(def, true);
      if (loose || body.some((b) => b.type === 'paragraph' && !b.tight)) for (const b of body) if (b.type === 'paragraph') b.tight = false;
      defs.push(body);
    }
    entries.push({ term, defs });
  }
  return { block: { type: 'deflist', entries }, end };
}

/** Pipe table at the start of `ls`; its caption may stand after a blank line. */
function pipeTable(ls: string[]): { block: ViewBlock; end: number } | null {
  if (ls.length < 2 || !ls[0].includes('|') || !/^[\s|:-]*-[\s|:-]*$/.test(ls[1]) || !ls[1].includes('|')) return null;
  let end = 2;
  while (end < ls.length && ls[end].includes('|') && !CAPTION.test(ls[end])) end++;
  const rows = ls.slice(0, end).map((l) => (l.trimStart().startsWith('|') ? l : `| ${l}`));
  let caption: Inline[] | null = null;
  const at = end < ls.length && isBlank(ls[end]) ? end + 1 : end;
  const c = at < ls.length ? CAPTION.exec(ls[at]) : null;
  if (c) {
    const words = [c[1]];
    for (end = at + 1; end < ls.length && !isBlank(ls[end]); end++) words.push(ls[end]);
    caption = text(words);
  } else if (end < ls.length && !isBlank(ls[end])) return null;
  return { block: { type: 'table', text: rows.join('\n'), caption }, end };
}

function read(ls: string[], inList: boolean): ViewBlock[] {
  const out: ViewBlock[] = [];
  const keep = (b: BlockBody) => out.push({ type: 'block', block: { ...b, after: '\n' } });
  for (let i = 0; i < ls.length; ) {
    if (isBlank(ls[i])) {
      i++;
      continue;
    }
    const fence = fenceEnd(ls, i);
    if (fence > 0) {
      keep(classify(ls.slice(i, fence).join('\n')));
      i = fence;
      continue;
    }
    const h = heading(ls[i]);
    if (h) {
      out.push({ type: 'heading', level: h.level, content: parseInline(h.text) });
      i++;
      continue;
    }
    const start = listStart(ls[i]);
    if (start) {
      const l = list(ls, i, start);
      out.push(l.block);
      i = l.end;
      continue;
    }
    const special = pipeTable(ls.slice(i));
    if (special) {
      out.push(special.block);
      i += special.end;
      continue;
    }
    if (!/^( {4}|\t|\s*<|\s*\[[^\]]+\]:)/.test(ls[i]) && defAfter(ls, i) > 0) {
      const d = deflist(ls, i);
      out.push(d.block);
      i = d.end;
      continue;
    }
    // Up to the next blank line; some blocks need none before them.
    const quote = QUOTE.test(ls[i]);
    const limit = blockEnd(ls, i);
    let end = i + 1;
    const plain = !/^\s*</.test(ls[i]) && !/^( {4}|\t)/.test(ls[i]) && !quote;
    while (end < limit && !isBlank(ls[end])) {
      if (plain && (heading(ls[end]) || QUOTE.test(ls[end]) || fenceEnd(ls, end) > 0 || (inList && listStart(ls[end])))) break;
      end++;
    }
    const part = ls.slice(i, end);
    const body = classify(part.join('\n'));
    // A pipe table directly after text is text.
    const row = body.type === 'raw' && body.reason === 'table' ? part.findIndex((l) => l.includes('|') && /^[\s|:-]*-[\s|:-]*$/.test(l)) : -1;
    if (body.type === 'raw' && body.reason === 'rule') out.push({ type: 'rule' });
    else if (body.type === 'refdefs' || (body.type === 'raw' && body.reason !== 'unsupported' && body.reason !== 'deflist' && row < 0)) keep(body);
    else out.push({ type: 'paragraph', content: text(part), tight: inList && (end === ls.length || !isBlank(ls[end])) });
    i = end;
  }
  return out;
}

/** The blocks of a Markdown text as DocDir reads them. */
export function readBlocks(src: string): ViewBlock[] {
  return read(src.replace(/\n+$/, '').split('\n'), false);
}
