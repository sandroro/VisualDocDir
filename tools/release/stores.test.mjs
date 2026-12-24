// Run: node --test tools/release/stores.test.mjs
import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import { TARGETS, marketplaceTargets, until } from './stores.mjs';

test('Marketplace: only validated packages of the version count', () => {
  const v = (version, targetPlatform, flags = 'validated') => ({ version, targetPlatform, flags });
  const answer = (versions) => ({ results: [{ extensions: [{ versions }] }] });
  assert.deepEqual(marketplaceTargets(answer([v('26.1.1', 'alpine-x64'), v('26.1.1', 'win32-x64', 'none'), v('26.1.0', 'linux-x64')]), '26.1.1'), ['alpine-x64']);
  assert.deepEqual(marketplaceTargets({ results: [{ extensions: [] }] }, '26.1.1'), []);
});

test('waiting: ends when public or when the time is over, errors are no answer', async () => {
  let n = 0;
  const sleep = async () => {};
  assert.equal(await until(async () => ++n === 3, 5, sleep), true);
  assert.equal(await until(async () => false, 2, sleep), false);
  assert.equal(await until(async () => { throw new Error('offline'); }, 0, sleep), undefined);
  assert.equal(await until(async () => { if (++n < 6) throw new Error('HTTP 500'); return true; }, 5, sleep), true);
});

test('Windows first, and the workflow builds exactly these packages', () => {
  assert.equal(TARGETS[0], 'win32-x64');
  const yml = fs.readFileSync(new URL('../../.github/workflows/release.yml', import.meta.url), 'utf8');
  const built = /for t in (.*); do/.exec(yml)[1].split(' ').map((t) => t.split(':')[0]);
  assert.deepEqual([...built].sort(), [...TARGETS].sort());
});
