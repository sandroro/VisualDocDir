// Unit tests of the Docker image of builds (ENV-002), as crates/vdd-app/src/image.rs.
import assert from 'node:assert/strict';
import * as fs from 'node:fs';
import { test } from 'node:test';

import lib from '../out/imagelib.js';

const repo = (f) => fs.readFileSync(new URL(`../../../${f}`, import.meta.url), 'utf8');
const ENTRY = '["docdir-entrypoint"]';

test('the pinned DocDir is the one of vdd-core', () => {
  const core = repo('crates/vdd-core/src/lib.rs');
  assert.ok(core.includes(`DOCDIR_IMAGE: &str = "${lib.DOCDIR_IMAGE}"`));
  assert.ok(core.includes(`DOCDIR_COMMIT: &str = "${lib.DOCDIR_COMMIT}"`));
});

test('auto takes the DocDir image if it is there and fits', async () => {
  const docdir = { image: lib.DOCDIR_IMAGE, docdir: true };
  const nix = { image: 'nixos/nix', docdir: false };
  assert.deepEqual(await lib.choose('auto', true, async () => ENTRY), docdir);
  assert.deepEqual(await lib.choose('auto', false, async () => ENTRY), nix);
  assert.deepEqual(await lib.choose('auto', true, async () => undefined), nix);
});

test('a chosen image is used and recognized', async () => {
  assert.deepEqual(await lib.choose('nixos/nix', true, async () => 'null'), { image: 'nixos/nix', docdir: false });
  assert.deepEqual(await lib.choose('registry.local/tools:1', false, async () => ENTRY), { image: 'registry.local/tools:1', docdir: true });
  assert.ok(lib.isDocdir('ghcr.io/sandroro/docdir@sha256:00', undefined));
  assert.ok(!lib.isDocdir('visualdocdir/docdir-nix:15770bd50c65', undefined));
  assert.equal(lib.forImport('auto'), 'nixos/nix');
  assert.equal(lib.forImport(lib.DOCDIR_IMAGE), 'nixos/nix');
});

test('collections that fit', () => {
  const coll = repo('crates/vdd-core/src/collection.flake.lock');
  assert.ok(lib.fits(coll, '', false));
  assert.ok(!lib.fits(coll.replaceAll(lib.DOCDIR_COMMIT, '0000'), '', true));
  const own = repo('flake.lock');
  assert.ok(!lib.fits(own, '', false));
  assert.ok(lib.fits(own, '', true));
  assert.ok(lib.tomlLists(repo('docdir.toml'), 'VDDMan'));
  assert.ok(!lib.tomlLists(repo('docdir.toml'), 'Other'));
  assert.ok(!lib.fits('no json', '', true));
});

test('both hosts run the same script', () => {
  const rust = repo('crates/vdd-app/src/image.rs').replaceAll('\\"', '"').replaceAll('\\\\', '\\').replaceAll('{{', '{').replaceAll('}}', '}');
  for (const line of lib.SETUP.split('\n')) assert.ok(rust.replaceAll('\\"', '"').includes(line.replaceAll('\\"', '"')), line);
  for (const part of lib.tomlTarget('{alias}', '{stage}').split("'")[1].split('; ')) assert.ok(rust.includes(part), part);
});
