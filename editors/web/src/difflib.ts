// Differences between two texts (lines, words) and between two rendered
// texts (COL-004). `mergeDom` marks insertions and deletions in one DOM;
// the old and the new side are the same DOM without the other marks.
//
// dd:urn:uuid:6e55f345-6317-4223-acd1-3498618469a7?rel=implement

export type Op = ' ' | '-' | '+';
/** Position in the old (`i`) and new (`j`) sequence; -1 where it is missing. */
export interface Step {
  op: Op;
  i: number;
  j: number;
}

/** Above this size of the table a changed middle part counts as replaced. */
const MAX_CELLS = 4_000_000;

/** Longest common subsequence of two sequences of keys. */
export function diffSeq(a: string[], b: string[]): Step[] {
  let head = 0;
  while (head < a.length && head < b.length && a[head] === b[head]) head++;
  let tail = 0;
  while (tail < a.length - head && tail < b.length - head && a[a.length - 1 - tail] === b[b.length - 1 - tail]) tail++;
  const n = a.length - head - tail;
  const m = b.length - head - tail;
  const out: Step[] = [];
  for (let i = 0; i < head; i++) out.push({ op: ' ', i, j: i });
  if (n * m > MAX_CELLS) {
    for (let i = 0; i < n; i++) out.push({ op: '-', i: head + i, j: -1 });
    for (let j = 0; j < m; j++) out.push({ op: '+', i: -1, j: head + j });
  } else {
    const w = m + 1;
    const lcs = new Uint32Array((n + 1) * w);
    for (let i = n - 1; i >= 0; i--) {
      for (let j = m - 1; j >= 0; j--) {
        lcs[i * w + j] = a[head + i] === b[head + j] ? lcs[(i + 1) * w + j + 1] + 1 : Math.max(lcs[(i + 1) * w + j], lcs[i * w + j + 1]);
      }
    }
    let i = 0;
    let j = 0;
    while (i < n || j < m) {
      if (i < n && j < m && a[head + i] === b[head + j]) out.push({ op: ' ', i: head + i++, j: head + j++ });
      else if (i < n && (j === m || lcs[(i + 1) * w + j] >= lcs[i * w + j + 1])) out.push({ op: '-', i: head + i++, j: -1 });
      else out.push({ op: '+', i: -1, j: head + j++ });
    }
  }
  for (let k = tail; k > 0; k--) out.push({ op: ' ', i: a.length - k, j: b.length - k });
  return out;
}

/** Words, runs of white space and single other characters. */
export function words(text: string): string[] {
  return text.match(/\s+|[\p{L}\p{N}_]+|[^\s\p{L}\p{N}_]/gu) ?? [];
}

const isWord = (s: string) => /[\p{L}\p{N}]/u.test(s);

/**
 * Differences in words, readable: blanks and punctuation alone between two
 * changes belong to the change; texts with little in common are replaced.
 */
function wordSteps(a: string[], b: string[], text: (k: string) => string): Step[] {
  const steps = diffSeq(a, b);
  const count = (list: string[]) => list.filter((k) => isWord(text(k))).length;
  const kept = steps.filter((s) => s.op === ' ' && isWord(text(a[s.i]))).length;
  const most = Math.max(count(a), count(b));
  const replaced = most > 3 && kept / most < 0.25;
  const out: Step[] = [];
  for (let at = 0; at < steps.length; ) {
    let end = at;
    while (end < steps.length && (steps[end].op === ' ') === (steps[at].op === ' ')) end++;
    const run = steps.slice(at, end);
    // Only kept words have a place in both texts.
    const between = () => at > 0 && end < steps.length && run.every((s) => !isWord(text(a[s.i])));
    if (run[0].op === ' ' && (replaced || between())) for (const s of run) out.push({ op: '-', i: s.i, j: -1 }, { op: '+', i: -1, j: s.j });
    else out.push(...run);
    at = end;
  }
  // Within one change the old words come first.
  const sorted: Step[] = [];
  for (let at = 0; at < out.length; ) {
    if (out[at].op === ' ') {
      sorted.push(out[at++]);
      continue;
    }
    let end = at;
    while (end < out.length && out[end].op !== ' ') end++;
    const run = out.slice(at, end);
    sorted.push(...run.filter((s) => s.op === '-'), ...run.filter((s) => s.op === '+'));
    at = end;
  }
  return sorted;
}

// ------------------------------------------------------------------- lines

/** A part of a line; `changed` within a line that exists on both sides. */
export type Part = { text: string; changed: boolean };
export interface Row {
  op: Op;
  /** Line numbers from 1. */
  old?: { line: number; parts: Part[] };
  new?: { line: number; parts: Part[] };
}

const linesOf = (s: string) => (s === '' ? [] : s.replace(/\n$/, '').split('\n'));

/** Lines side by side; a replaced line (`-` and `+` in one row) shows its changed words. */
export function lineRows(old: string, neu: string): Row[] {
  const a = linesOf(old);
  const b = linesOf(neu);
  const steps = diffSeq(a, b);
  const out: Row[] = [];
  const whole = (text: string): Part[] => [{ text, changed: false }];
  for (let at = 0; at < steps.length; ) {
    const s = steps[at];
    if (s.op === ' ') {
      out.push({ op: ' ', old: { line: s.i + 1, parts: whole(a[s.i]) }, new: { line: s.j + 1, parts: whole(b[s.j]) } });
      at++;
      continue;
    }
    const del: number[] = [];
    const ins: number[] = [];
    for (; at < steps.length && steps[at].op !== ' '; at++) (steps[at].op === '-' ? del : ins).push(steps[at].op === '-' ? steps[at].i : steps[at].j);
    for (let k = 0; k < Math.max(del.length, ins.length); k++) {
      const [i, j] = [del[k], ins[k]];
      if (i === undefined) out.push({ op: '+', new: { line: j + 1, parts: whole(b[j]) } });
      else if (j === undefined) out.push({ op: '-', old: { line: i + 1, parts: whole(a[i]) } });
      else {
        const [x, y] = [words(a[i]), words(b[j])];
        const left: Part[] = [];
        const right: Part[] = [];
        const add = (list: Part[], text: string, changed: boolean) => {
          const last = list[list.length - 1];
          if (last && last.changed === changed) last.text += text;
          else list.push({ text, changed });
        };
        for (const w of wordSteps(x, y, (t) => t)) {
          if (w.op !== '+') add(left, x[w.i], w.op === '-');
          if (w.op !== '-') add(right, y[w.j], w.op === '+');
        }
        out.push({ op: '-', old: { line: i + 1, parts: left }, new: { line: j + 1, parts: right } });
      }
    }
  }
  return out;
}

// --------------------------------------------------------------------- DOM

const BLOCKS = /^(P|H[1-6]|UL|OL|LI|TABLE|THEAD|TBODY|TFOOT|TR|TD|TH|CAPTION|PRE|BLOCKQUOTE|DIV|FIGURE|FIGCAPTION|DL|DT|DD|SECTION|DETAILS|SUMMARY|HR)$/;
const isBlock = (n: Node) => n.nodeType === 1 && BLOCKS.test((n as Element).tagName);
const holdsBlocks = (e: Element) => Array.from(e.childNodes).some(isBlock);

export const DEL = 'vdd-del';
export const INS = 'vdd-ins';

/** A word, or an element without text (picture, line break), in its formatting. */
interface Token {
  key: string;
  text: string;
  /** Element of its own; null for text. */
  atom: Element | null;
  /** Inline elements around it, outermost first. */
  path: Element[];
}

function signature(e: Element): string {
  return `${e.tagName}${Array.from(e.attributes)
    .filter((a) => a.name !== 'title')
    .map((a) => `|${a.name}=${a.value}`)
    .sort()
    .join('')}`;
}

function tokens(e: Element): Token[] {
  const out: Token[] = [];
  const walk = (n: Node, path: Element[]) => {
    const around = path.map(signature).join('>');
    if (n.nodeType === 3) for (const text of words(n.textContent ?? '')) out.push({ key: `${text}\0${around}`, text, atom: null, path });
    else if (n.nodeType === 1) {
      const c = n as Element;
      if (!c.textContent) out.push({ key: `\0${c.outerHTML}\0${around}`, text: '', atom: c, path });
      else c.childNodes.forEach((x) => walk(x, [...path, c]));
    }
  };
  e.childNodes.forEach((c) => walk(c, []));
  return out;
}

/** Appends tokens to `parent`, rebuilding their formatting. */
function emit(parent: Element, list: Token[]): void {
  let open: { source: Element; copy: Element }[] = [];
  for (const t of list) {
    let same = 0;
    while (same < open.length && same < t.path.length && open[same].source === t.path[same]) same++;
    open = open.slice(0, same);
    for (const source of t.path.slice(same)) {
      const copy = source.cloneNode(false) as Element;
      (open[open.length - 1]?.copy ?? parent).append(copy);
      open.push({ source, copy });
    }
    (open[open.length - 1]?.copy ?? parent).append(t.atom ? t.atom.cloneNode(true) : t.text);
  }
}

function mergeInline(out: Element, a: Element, b: Element): void {
  const x = tokens(a);
  const y = tokens(b);
  const steps = wordSteps(
    x.map((t) => t.key),
    y.map((t) => t.key),
    (k) => k.slice(0, k.indexOf('\0')),
  );
  for (let at = 0; at < steps.length; ) {
    const op = steps[at].op;
    const run: Token[] = [];
    for (; at < steps.length && steps[at].op === op; at++) run.push(op === '-' ? x[steps[at].i] : y[steps[at].j]);
    if (op === ' ') emit(out, run);
    else {
      const mark = document.createElement(op === '-' ? 'del' : 'ins');
      mark.className = op === '-' ? DEL : INS;
      emit(mark, run);
      out.append(mark);
    }
  }
}

/** How much two blocks have in common, 0 … 1; 0 for different kinds. */
function similarity(a: Node, b: Node): number {
  if (!isBlock(a) || !isBlock(b) || (a as Element).tagName !== (b as Element).tagName) return a.isEqualNode(b) ? 1 : 0;
  if (a.isEqualNode(b)) return 1;
  const count = new Map<string, number>();
  const x = words(a.textContent ?? '').filter(isWord);
  const y = words(b.textContent ?? '').filter(isWord);
  if (!x.length && !y.length) return 0.5;
  x.forEach((w) => count.set(w, (count.get(w) ?? 0) + 1));
  let common = 0;
  for (const w of y) {
    const n = count.get(w) ?? 0;
    if (n > 0) {
      common++;
      count.set(w, n - 1);
    }
  }
  return (2 * common) / (x.length + y.length);
}

const SIMILAR = 0.4;

/** Pairs blocks that are equal or similar, in order; null: only on one side. */
function align(a: Node[], b: Node[]): [Node | null, Node | null][] {
  let head = 0;
  while (head < a.length && head < b.length && a[head].isEqualNode(b[head])) head++;
  let tail = 0;
  while (tail < a.length - head && tail < b.length - head && a[a.length - 1 - tail].isEqualNode(b[b.length - 1 - tail])) tail++;
  const x = a.slice(head, a.length - tail);
  const y = b.slice(head, b.length - tail);
  const out: [Node | null, Node | null][] = a.slice(0, head).map((n, i) => [n, b[i]]);
  if (x.length === 1 && y.length === 1 && isBlock(x[0]) && isBlock(y[0]) && (x[0] as Element).tagName === (y[0] as Element).tagName) out.push([x[0], y[0]]);
  else if (x.length * y.length > 40_000) out.push(...x.map((n): [Node, null] => [n, null]), ...y.map((n): [null, Node] => [null, n]));
  else {
    const w = y.length + 1;
    const sim = x.map((p) => y.map((q) => similarity(p, q)));
    const best = new Float64Array((x.length + 1) * w);
    for (let i = x.length - 1; i >= 0; i--) {
      for (let j = y.length - 1; j >= 0; j--) {
        const pair = sim[i][j] >= SIMILAR ? sim[i][j] + best[(i + 1) * w + j + 1] : 0;
        best[i * w + j] = Math.max(pair, best[(i + 1) * w + j], best[i * w + j + 1]);
      }
    }
    let i = 0;
    let j = 0;
    while (i < x.length || j < y.length) {
      const here = best[i * w + j];
      if (i < x.length && j < y.length && sim[i][j] >= SIMILAR && here === sim[i][j] + best[(i + 1) * w + j + 1]) out.push([x[i++], y[j++]]);
      else if (i < x.length && (j === y.length || here === best[(i + 1) * w + j])) out.push([x[i++], null]);
      else out.push([null, y[j++]]);
    }
  }
  for (let k = tail; k > 0; k--) out.push([a[a.length - k], b[b.length - k]]);
  return out;
}

function mergeChildren(out: Element | DocumentFragment, a: ParentNode, b: ParentNode): void {
  const items = (p: ParentNode) => Array.from(p.childNodes).filter((n) => n.nodeType === 1 || (n.nodeType === 3 && !!n.textContent?.trim()));
  const [x, y] = [items(a), items(b)];
  // Cells of a row belong together by their column.
  const row = (out as Element).tagName === 'TR' && x.length === y.length;
  for (const [p, q] of row ? x.map((n, i): [Node, Node] => [n, y[i]]) : align(x, y)) {
    if (p && q) {
      if (p.isEqualNode(q) || !isBlock(q)) out.append(q.cloneNode(true));
      else out.append(mergeBlock(p as Element, q as Element));
      continue;
    }
    const cls = p ? DEL : INS;
    const copy = (p ?? q)!.cloneNode(true);
    if (isBlock(copy)) {
      (copy as Element).classList.add(cls);
      out.append(copy);
    } else {
      const mark = document.createElement(p ? 'del' : 'ins');
      mark.className = cls;
      mark.append(copy);
      out.append(mark);
    }
  }
}

function mergeBlock(a: Element, b: Element): Element {
  const out = b.cloneNode(false) as Element;
  if (holdsBlocks(a) || holdsBlocks(b)) mergeChildren(out, a, b);
  else mergeInline(out, a, b);
  return out;
}

/** Both texts in one, with `DEL` and `INS` around what differs. */
export function mergeDom(old: ParentNode, neu: ParentNode): DocumentFragment {
  const out = document.createDocumentFragment();
  mergeChildren(out, old, neu);
  return out;
}

/** One side of a merged text; its own changes stay marked. */
export function sideOf(merged: DocumentFragment, side: 'old' | 'new'): DocumentFragment {
  const out = merged.cloneNode(true) as DocumentFragment;
  out.querySelectorAll(`.${side === 'old' ? INS : DEL}`).forEach((e) => e.remove());
  return out;
}

/** Whether a reader sees a difference; comments or unfilled placeholders show none. */
export function hasChanges(merged: DocumentFragment): boolean {
  return Array.from(merged.querySelectorAll(`.${DEL}, .${INS}`)).some((e) => !!e.textContent?.trim() || !!e.querySelector('img, svg, hr, video, input'));
}
