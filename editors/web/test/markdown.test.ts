// Round-trip and parser tests for the DocDir Markdown dialect.

import { test } from 'node:test';
import * as assert from 'node:assert/strict';
import * as fs from 'node:fs';
import * as path from 'node:path';

import { Block, Inline, parse, serialize, serializeBody, serializeInline } from '../src/markdown';

const repo = path.resolve(__dirname, '../../../..');

function markdownFiles(dir: string, out: string[] = []): string[] {
  if (!fs.existsSync(dir)) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) markdownFiles(p, out);
    else if (e.name === 'text.md' || e.name === 'text.item.md') out.push(p);
  }
  return out;
}

const corpus = [
  ...markdownFiles(path.join(repo, 'doc/VDDReq')),
  ...markdownFiles(path.join(repo, 'external/DocDir/doc')),
];

test('corpus: unchanged documents serialize byte-identically', () => {
  assert.ok(fs.existsSync(path.join(repo, 'external/DocDir/doc')), 'external/DocDir/doc fehlt – Submodule holen: git submodule update --init');
  assert.ok(corpus.length > 300, `corpus too small: ${corpus.length}`);
  const stats: Record<string, number> = {};
  for (const file of corpus) {
    // The submodule may be checked out with CRLF; DocDir itself uses LF.
    const src = fs.readFileSync(file, 'utf8').replace(/\r\n/g, '\n');
    const blocks = parse(src);
    assert.equal(serialize(blocks), src, file);
    for (const b of blocks) {
      const key = b.type === 'raw' ? `raw:${b.reason}` : b.type;
      stats[key] = (stats[key] ?? 0) + 1;
    }
  }
  const total = Object.values(stats).reduce((a, b) => a + b, 0);
  const editable = total - Object.entries(stats).filter(([k]) => k.startsWith('raw:')).reduce((a, [, v]) => a + v, 0);
  console.log(`blocks: ${total}, visually editable: ${editable} (${((100 * editable) / total).toFixed(1)} %)`, stats);
  // "unsupported" means the parser did not round-trip a block it thought it understood.
  assert.ok((stats['raw:unsupported'] ?? 0) / total < 0.05, JSON.stringify(stats));
});

test('every structured block round-trips on its own', () => {
  for (const file of corpus) {
    for (const b of parse(fs.readFileSync(file, 'utf8').replace(/\r\n/g, '\n'))) {
      if (b.type !== 'raw') assert.equal(serializeBody(parse(serializeBody(b))[0]), serializeBody(b), file);
    }
  }
});

function only(src: string): Block {
  const b = parse(src);
  assert.equal(b.length, 1, JSON.stringify(b));
  return b[0];
}

test('headings with attributes', () => {
  const b = only('# Purpose and Scope {#scope}\n');
  assert.equal(b.type, 'heading');
  if (b.type === 'heading') {
    assert.equal(b.attrs, '{#scope}');
    assert.deepEqual(b.content, [{ type: 'text', text: 'Purpose and Scope', marks: [] }]);
  }
});

test('DocDir reference links and definitions', () => {
  const blocks = parse('See [][DD] and [the manual][Man].\n\n[DD]: dd:urn:uuid:1?rel=apply\n[Man]: dd:urn:uuid:2\n');
  assert.equal(blocks.length, 2);
  const p = blocks[0];
  assert.equal(p.type, 'paragraph');
  if (p.type === 'paragraph') {
    assert.deepEqual(p.content[1], { type: 'autoref', ref: 'DD' });
    assert.deepEqual(p.content[3], { type: 'text', text: 'the manual', marks: [{ type: 'link', form: 'full', ref: 'Man' }] });
  }
  const d = blocks[1];
  assert.equal(d.type, 'refdefs');
  if (d.type === 'refdefs') assert.deepEqual(d.defs.map((x) => x.label), ['DD', 'Man']);
});

test('one sentence per line is kept (soft breaks)', () => {
  const src = 'First sentence.\nSecond **bold\nacross** lines.\n';
  const b = only(src);
  assert.equal(b.type, 'paragraph');
  assert.equal(serialize([b]), src);
});

test('intraword underscores and escapes', () => {
  const b = only('snake_case_name and \\*literal\\* and _em_\n');
  assert.equal(b.type, 'paragraph');
  if (b.type === 'paragraph') {
    assert.equal(b.content[0].type === 'text' && b.content[0].text, 'snake_case_name and *literal* and ');
    assert.deepEqual(b.content[1], { type: 'text', text: 'em', marks: [{ type: 'em', delim: '_' }] });
  }
});

test('lists with continuation lines; nested lists stay raw', () => {
  const b = only('- one\n  continued\n- two\n');
  assert.equal(b.type, 'list');
  assert.equal(only('1. a\n2. b\n').type, 'list');
  const nested = only('- a\n  - b\n');
  assert.equal(nested.type === 'raw' && nested.reason, 'nested-list');
});

test('code fences, includes, tables, definition lists and placeholders', () => {
  const code = only('```{.c}\nint x;\n```\n');
  assert.equal(code.type, 'code');
  const inc = only('```{include=./name.txt}\n```\n');
  assert.equal(inc.type === 'raw' && inc.reason, 'include');
  const tbl = only('| a | b |\n|---|---|\n| 1 | 2 |\n');
  assert.equal(tbl.type === 'raw' && tbl.reason, 'table');
  const dl = only('Term\n~ Definition\n');
  assert.equal(dl.type === 'raw' && dl.reason, 'deflist');
  const ph = only('<div data-dd-placeholder="applicable-docs" />\n');
  assert.equal(ph.type === 'raw' && ph.reason, 'placeholder');
});

test('text typed in the editor is escaped', () => {
  const content: Inline[] = [{ type: 'text', text: '2 * 3 = [x] <b> ~~ a_b _c', marks: [] }];
  assert.equal(serializeInline(content, '', true), '2 \\* 3 = \\[x\\] &lt;b> \\~\\~ a_b \\_c');
  const heading: Inline[] = [{ type: 'text', text: '# not a heading', marks: [] }];
  assert.equal(serializeInline(heading, '', true), '\\# not a heading');
});

test('typed `<name>` is text for DocDir, too (CHK-006)', () => {
  assert.equal(serializeInline([{ type: 'text', text: 'a <Größe> b < c', marks: [] }]), 'a &lt;Größe> b < c');
  const b = only('a &lt;name> b\n') as any;
  assert.equal(b.type, 'paragraph');
  assert.equal(b.content[0].text, 'a <name> b');
  // Other entities and the old form stay as they are in the source.
  for (const src of ['a &gt; &lt; b\n', 'a \\<name> b\n', '`&lt;a`\n']) assert.equal(serialize(parse(src)), src);
});
