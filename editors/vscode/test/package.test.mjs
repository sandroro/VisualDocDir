// Unit tests of the VSIX packaging options (scripts/vsixoptions.mjs): offline
// VSIX with relative README links, store VSIX with links pinned to the tag.
// Run: npm test.
// dd:urn:uuid:f70380de-c6bf-4139-a0f1-747c6440a2e0?rel=verify
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { vsixOptions } from '../scripts/vsixoptions.mjs';

const dir = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const manifest = JSON.parse(fs.readFileSync(path.join(dir, 'package.json'), 'utf8'));

test('the VSIX for the GitHub release keeps README links relative (offline)', () => {
  const o = vsixOptions([], manifest, dir);
  assert.equal(o.rewriteRelativeLinks, false);
  assert.equal(o.baseImagesUrl, undefined);
  assert.equal(o.skipLicense, true);
  assert.equal(o.preRelease, false);
  assert.equal(o.target, undefined);
});

test('the store VSIX links README images to the release tag under editors/vscode', () => {
  const o = vsixOptions(['--store'], manifest, dir);
  const repo = 'https://github.com/sandroro/VisualDocDir';
  assert.equal(o.baseImagesUrl, `${repo}/raw/v${manifest.version}/editors/vscode/`);
  assert.equal(o.baseContentUrl, `${repo}/blob/v${manifest.version}/editors/vscode/`);
  assert.equal(o.rewriteRelativeLinks, undefined);
});

test('target, pre-release and output file are passed on', () => {
  const o = vsixOptions(['--store', '--target', 'linux-x64', '--pre-release', '--out', 'x.vsix'], manifest, dir);
  assert.equal(o.target, 'linux-x64');
  assert.equal(o.preRelease, true);
  assert.equal(o.packagePath, 'x.vsix');
});

test('unknown options and options without value are refused', () => {
  assert.throws(() => vsixOptions(['--no-rewrite-relative-links'], manifest, dir), /unknown option/);
  assert.throws(() => vsixOptions(['--target'], manifest, dir), /needs a value/);
  assert.throws(() => vsixOptions(['--target', '--store'], manifest, dir), /needs a value/);
});

test('every relative README image exists in the extension folder (the pinned links resolve)', () => {
  const readme = fs.readFileSync(path.join(dir, 'README.md'), 'utf8');
  const links = [...readme.matchAll(/!\[[^\]]*\]\(([^)\s]+)/g)].map((m) => m[1]).filter((l) => !/^[a-z]+:/i.test(l));
  assert.ok(links.length > 0, 'README without relative images');
  for (const l of links) assert.ok(fs.existsSync(path.join(dir, l)), `missing: ${l}`);
});
