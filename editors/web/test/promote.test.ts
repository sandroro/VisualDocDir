// Detection of tables, images and diagrams (STR-018).

import { test } from 'node:test';
import * as assert from 'node:assert/strict';

import { setObjectTypes } from '../src/objects';
import { isObject, objectAt } from '../src/promote';
import type { ObjectType } from '../src/types';

const type = (ext: string, languages: string[]): ObjectType => ({ ext, name: ext, class: 'diagram', files: [ext], languages, mime: 'text/plain', template: '\n' });
setObjectTypes([type('plantuml', ['plantuml', 'puml']), type('dot', ['dot', 'graphviz']), type('ditaa', ['ditaa'])]);

test('blocks that can become a fragment', () => {
  for (const s of [
    '| A | B |\n| --- | --- |\n| 1 | 2 |',
    'A | B\n---|---\n1 | 2',
    '+---+\n| a |\n+===+\n| 1 |\n+---+',
    '| A |\n| --- |\n| 1 |\nTable: Mit Beschriftung',
    '![Bild](a.png)',
    '![Bild][B]',
    '![](data:image/png;base64,AAAA){width=50%}\n',
    '```plantuml\nA -> B\n```',
    '~~~ {.dot caption="G"}\ndigraph {}\n~~~',
    '``` {.include .ditaa include=x.txt}\n```',
  ])
    assert.ok(isObject(s), s);
  for (const s of ['Text', 'Text ![Bild](a.png)', '![a](a.png) ![b](b.png)', '```rust\nlet dot = 1;\n```', '```\nplantuml\n```', 'Table: nur Beschriftung', 'Table: zwei\nZeilen', '- Liste', '| kein Trenner |', ''])
    assert.ok(!isObject(s), s);
});

test('object at the cursor', () => {
  const table = '| A |\n| --- |\n| 1 |';
  assert.equal(objectAt(['x', table, 'Table: T', '![a](a.png)'], 1), 1);
  assert.equal(objectAt(['x', table, 'Table: T', '![a](a.png)'], 2), 1);
  assert.equal(objectAt(['x', 'Table: T', table, '![a](a.png)'], 1), 2);
  assert.equal(objectAt(['x', table, 'y'], 0), 1, 'the only object');
  assert.equal(objectAt(['x', table, '![a](a.png)'], 0), -1, 'not clear');
  assert.equal(objectAt(['x'], 0), -1);
});

test('a format new in the document model is recognized without changes (NFR-010)', () => {
  const block = '```mermaid\ngraph TD\n```';
  assert.ok(!isObject(block));
  setObjectTypes([type('mermaid', ['mermaid'])]);
  assert.ok(isObject(block));
});
