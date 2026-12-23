// EDT-006: HTML tables with merged cells in the table editor.

import { test } from 'node:test';
import * as assert from 'node:assert/strict';

import { JSDOM } from 'jsdom';

const dom = new JSDOM('<!DOCTYPE html><body></body>');
Object.assign(globalThis, { document: dom.window.document, window: dom.window });

import { editHtmlTable, findHtmlTable, mdCell, mdCells, parseCsv, parseMarkdownTable, serializeCsv, serializeMarkdownTable } from '../src/tables';

const SRC = `<p>Intro</p>
<table>
<thead><tr><th>A</th><th>B</th><th>C</th></tr></thead>
<tbody>
<tr><td rowspan="2">x</td><td colspan="2">y</td></tr>
<tr><td>1</td><td>2</td></tr>
</tbody>
</table>
<p>Outro</p>
`;

test('finds the table part of a source', () => {
  const r = findHtmlTable(SRC)!;
  assert.ok(SRC.slice(r[0], r[1]).startsWith('<table>'));
  assert.ok(SRC.slice(r[0], r[1]).endsWith('</table>'));
  assert.equal(findHtmlTable('<p>no table</p>'), null);
});

test('edits cells, keeps spans and the text around the table', async () => {
  const done = editHtmlTable(SRC, { t: (en) => en, title: 'T' });
  const d = dom.window.document;
  const cells = Array.from(d.querySelectorAll('.vdd-html-grid textarea')) as HTMLTextAreaElement[];
  assert.equal(cells.length, 7);
  const merged = cells[3].parentElement as HTMLTableCellElement;
  assert.equal(merged.rowSpan, 2);
  assert.equal((cells[4].parentElement as HTMLTableCellElement).colSpan, 2);
  // The last row is covered by the row span: it cannot be removed.
  const button = (label: string) => Array.from(d.querySelectorAll('.vdd-table-editor button')).find((b) => b.textContent === label) as HTMLElement;
  button('− last row').click();
  assert.equal(d.querySelectorAll('.vdd-html-grid tr').length, 3);
  cells[3].value = '<b>x2</b>';
  cells[3].dispatchEvent(new dom.window.Event('input'));
  button('+ row').click();
  assert.equal(d.querySelectorAll('.vdd-html-grid tr').length, 4);
  button('Save').click();
  const out = (await done)!;
  assert.ok(out.startsWith('<p>Intro</p>\n<table>'));
  assert.ok(out.endsWith('</table>\n<p>Outro</p>\n'));
  assert.ok(out.includes('<td rowspan="2"><b>x2</b></td>'));
  assert.ok(out.includes('<td colspan="2">y</td>'));
  assert.ok(out.includes('<tr><td></td><td></td><td></td></tr>'));
});

test('CSV captions are written in DocDir format (row of empty fields, padded caption)', () => {
  const t = { header: ['H1', 'H2', 'H3'], rows: [['D1', 'D2', 'D3']], caption: 'Titel, kurz' };
  const csv = serializeCsv(t);
  assert.equal(csv, 'H1,H2,H3\nD1,D2,D3\n,,\n"Titel, kurz",,\n');
  const back = parseCsv(csv);
  assert.equal(back.caption, 'Titel, kurz');
  assert.equal(back.rows.length, 1);
  // The older form (empty line, single field) is still read.
  assert.equal(parseCsv('H1,H2\nA,B\n\nAlt\n').caption, 'Alt');
  // One column: a blank line would be skipped and the caption read as a row.
  assert.equal(serializeCsv({ header: ['A'], rows: [['1']], caption: 'C' }), 'A\n1\n""\nC\n');
  assert.equal(parseCsv('A\n1\n""\nC\n').caption, 'C');
});

// Same cases as in crates/vdd-core/src/md_table.rs, checked with DocDir's Pandoc.
test('Markdown table cells as Pandoc reads them', () => {
  const cases: [string, string[]][] = [
    ['| `c|d` | e |', ['`c|d`', 'e']],
    ['| ``a`|b`` | c |', ['``a`|b``', 'c']],
    ['| a ` b | c ` d | e |', ['a ` b | c ` d', 'e']],
    ['| \\`a|b` | c |', ['\\`a', 'b`', 'c']],
    ['| a\\\\|b | c |', ['a\\\\', 'b', 'c']],
    ['| `a\\`|b` | c |', ['`a\\`', 'b`', 'c']],
    ['| ` | a |', ['`', 'a']],
    ['| a &#124; b | `&#124;` |', ['a | b', '`&#124;`']],
    ['|| b |', ['', 'b']],
    ['| a | |', ['a', '']],
    ['| c\\|d | e |', ['c|d', 'e']],
  ];
  for (const [line, cells] of cases) assert.deepEqual(mdCells(line), cells, line);
});

test('a | typed into a cell stays in the cell', () => {
  for (const [cell, source] of [['a|b', 'a&#124;b'], ['`a|b` | c', '`a|b` &#124; c'], ['a ` b', 'a \\` b'], ['a\\|b', 'a\\&#124;b']]) assert.equal(mdCell(cell), source);
  const text = serializeMarkdownTable({ header: ['A', 'B'], rows: [['x|y', '`c|d`']], caption: null });
  assert.equal(text, '| A | B |\n| --- | --- |\n| x&#124;y | `c|d` |');
  assert.deepEqual(parseMarkdownTable(text)!.rows, [['x|y', '`c|d`']]);
  // Rows of earlier versions are repaired by saving them.
  assert.equal(serializeMarkdownTable(parseMarkdownTable('| A |\n| --- |\n| x\\|y |')!), '| A |\n| --- |\n| x&#124;y |');
});

test('CSV: no row is taken for a caption or lost', () => {
  assert.deepEqual(parseCsv('A,B\n,\n3,4\n5,6\n'), { header: ['A', 'B'], rows: [['', ''], ['3', '4'], ['5', '6']], caption: null });
  assert.deepEqual(parseCsv('A,B\n"a\nb",2\n\nCap\n'), { header: ['A', 'B'], rows: [['a\nb', '2']], caption: 'Cap' });
  assert.deepEqual(parseCsv('A,B\n1,2\n,\nCap,\n'), { header: ['A', 'B'], rows: [['1', '2']], caption: 'Cap' });
});
