// Preview and comparison read Markdown like DocDir (PRV-001). `pandoc.json`
// holds Pandoc's HTML for each case; where Pandoc is installed, the test also
// checks that file against DocDir's current options (UPDATE_PANDOC=1 rewrites it).

import { test } from 'node:test';
import * as assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';

import { Inline } from '../src/markdown';
import { readBlocks, ViewBlock } from '../src/viewblocks';

const web = path.resolve(__dirname, '../..');
const file = path.join(web, 'test/pandoc.json');
const cases: { md: string; html: string }[] = JSON.parse(fs.readFileSync(file, 'utf8'));

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const inline = (list: Inline[]) =>
  list
    .map((n) => (n.type === 'softbreak' ? ' ' : n.type === 'text' ? n.marks.reduceRight((s, m) => (m.type === 'strong' || m.type === 'code' ? `<${m.type}>${s}</${m.type}>` : s), esc(n.text)) : ''))
    .join('');

function html(list: ViewBlock[]): string {
  return list
    .map((b) => {
      switch (b.type) {
        case 'paragraph':
          return b.tight ? inline(b.content) : `<p>${inline(b.content)}</p>`;
        case 'heading':
          return `<h${b.level}>${inline(b.content)}</h${b.level}>`;
        case 'rule':
          return '<hr />';
        case 'list': {
          const items = b.items.map((x) => `<li>${html(x.blocks)}</li>`).join('');
          return b.style ? `<ol type="${b.style}">${items}</ol>` : `<ul>${items}</ul>`;
        }
        case 'deflist':
          return `<dl>${b.entries.map((e) => `<dt>${inline(e.term)}</dt>${e.defs.map((d) => `<dd>${html(d)}</dd>`).join('')}`).join('')}</dl>`;
        case 'table':
          return `<table>${b.caption ? `<caption>${inline(b.caption)}</caption>` : ''}`;
        case 'block':
          return b.block.type === 'code' ? `<pre><code>${esc(b.block.code)}</code></pre>` : '';
      }
    })
    .join('');
}

/** Line breaks between tags mean nothing; of a table only its caption counts. */
const norm = (s: string) =>
  s
    .replace(/<table>\s*(<caption>.*?<\/caption>)?.*?<\/table>/gs, '<table>$1')
    .replace(/\s*\n\s*/g, ' ')
    .replace(/\s*(<\/?(?:p|ul|ol|li|dl|dt|dd|h\d|pre|table|caption|hr)\b[^>]*>)\s*/g, '$1')
    .trim();

test('Markdown is read like Pandoc with the options of DocDir', () => {
  for (const c of cases) assert.equal(norm(html(readBlocks(c.md))), norm(c.html), JSON.stringify(c.md));
});

test('pandoc.json matches the options of DocDir', (t) => {
  const script = fs.readFileSync(path.join(web, '../../external/DocDir/pkgs/compile-workdir/lib/redo/docdir.bash'), 'utf8');
  const from = /markdown_strict[a-z_+]+/.exec(script)![0];
  if (spawnSync('pandoc', ['--version']).status !== 0) return t.skip('no pandoc');
  const now = cases.map((c) => ({ md: c.md, html: spawnSync('pandoc', ['-r', from, '-t', 'html', '--wrap=none'], { input: c.md, encoding: 'utf8' }).stdout }));
  if (process.env.UPDATE_PANDOC) fs.writeFileSync(file, JSON.stringify(now, null, 2) + '\n');
  else now.forEach((c, i) => assert.equal(norm(c.html), norm(cases[i].html), JSON.stringify(c.md)));
});
