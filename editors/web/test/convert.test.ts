// Markdown ↔ ProseMirror conversion keeps untouched content byte-identical.

import { test } from 'node:test';
import * as assert from 'node:assert/strict';
import * as fs from 'node:fs';
import * as path from 'node:path';

import { blocksToMarkdown, markdownToBlocks, Originals } from '../src/convert';
import { schema } from '../src/schema';

const repo = path.resolve(__dirname, '../../../..');

function files(dir: string, out: string[] = []): string[] {
  if (!fs.existsSync(dir)) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) files(p, out);
    else if (e.name === 'text.md') out.push(p);
  }
  return out;
}

function fragment(src: string, originals: Originals) {
  return schema.nodes.fragment.create({ md: true }, markdownToBlocks(src, originals));
}

test('corpus: fragment → editor → Markdown is byte-identical', () => {
  let checked = 0;
  for (const file of [...files(path.join(repo, 'doc/VDDReq')), ...files(path.join(repo, 'external/DocDir/doc'))]) {
    const src = fs.readFileSync(file, 'utf8').replace(/\r\n/g, '\n');
    // Files are normalized to one final newline when written by the editor.
    if (!src.endsWith('\n') || src.endsWith('\n\n') || /^\s*\n/.test(src)) continue;
    const originals: Originals = new Map();
    const node = fragment(src, originals);
    node.check();
    assert.equal(blocksToMarkdown(node, originals), src, file);
    checked++;
  }
  assert.ok(fs.existsSync(path.join(repo, 'external/DocDir/doc')), 'external/DocDir/doc fehlt – Submodule holen: git submodule update --init');
  assert.ok(checked > 300, `${checked}`);
});

test('editing one paragraph changes only that paragraph', () => {
  const src = 'Intro with **bold** and [][Ref].\n\nSecond paragraph\nwith two lines.\n\n[Ref]: dd:urn:uuid:1?rel=see\n';
  const originals: Originals = new Map();
  const node = fragment(src, originals);
  // Replace the text of the second paragraph's first line.
  const second = node.child(1);
  const edited = second.copy(second.content.replaceChild(0, schema.text('Zweiter Absatz')));
  const changed = node.copy(node.content.replaceChild(1, edited));
  assert.equal(
    blocksToMarkdown(changed, originals),
    'Intro with **bold** and [][Ref].\n\nZweiter Absatz\nwith two lines.\n\n[Ref]: dd:urn:uuid:1?rel=see\n',
  );
});

test('new list items continue the list style', () => {
  const originals: Originals = new Map();
  const node = fragment('1. one\n2. two\n', originals);
  const list = node.child(0);
  const item = schema.nodes.list_item.create({}, schema.nodes.paragraph.create({}, schema.text('three')));
  const changed = node.copy(node.content.replaceChild(0, list.copy(list.content.addToEnd(item))));
  assert.equal(blocksToMarkdown(changed, originals), '1. one\n2. two\n3. three\n');
});

test('reference definitions added after the last block get a blank line', () => {
  // A link inserted at the end of a list: without the blank line the
  // definitions would continue the list item and the links not resolve.
  const originals: Originals = new Map();
  const node = fragment('1. one\n2. two\n', originals);
  const defs = schema.nodes.refdefs.create({ defs: [{ label: 'A', space: ' ', url: 'dd:urn:uuid:1' }], after: '\n' });
  const more = schema.nodes.refdefs.create({ defs: [{ label: 'B', space: ' ', url: 'dd:urn:uuid:2' }], after: '\n' });
  const changed = node.copy(node.content.addToEnd(defs).addToEnd(more));
  assert.equal(blocksToMarkdown(changed, originals), '1. one\n2. two\n\n[A]: dd:urn:uuid:1\n[B]: dd:urn:uuid:2\n');
});
