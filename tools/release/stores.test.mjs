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

test('Windows first, and nix build makes exactly these packages', () => {
  assert.equal(TARGETS[0], 'win32-x64');
  const nix = fs.readFileSync(new URL('../nix/modules/vsix.nix', import.meta.url), 'utf8');
  const built = [...nix.matchAll(/\(store "([^"]+)" (\w+)\)/g)].map((m) => [m[1], m[2]]);
  assert.deepEqual(built.map(([target]) => target).sort(), [...TARGETS].sort());
  // Each platform gets its own language server.
  for (const [target, server] of built) assert.equal(server, target.startsWith('win32') ? 'windows' : 'linux');
});
