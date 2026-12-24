#!/usr/bin/env node
// Publishes the VSIX packages of all platforms to the VS Code Marketplace
// (VSCE_PAT) and Open VSX (OVSX_PAT) and waits until each one can be
// downloaded (NFR-007). "Published" of vsce and ovsx only means "uploaded":
// both stores check a package afterwards and hide it until then, or for good.
// 26.1.1 was uploaded for three platforms within 15 seconds and only the first
// (alpine-x64) appeared in the Marketplace, none in Open VSX. So Windows comes
// first and the next package follows when the one before is public.
//
//   node tools/release/stores.mjs publish <dir with visualdocdir-<version>-<target>.vsix> <version>
//   node tools/release/stores.mjs check <version>      # only looks, needs no token
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const TARGETS = ['win32-x64', 'linux-x64', 'alpine-x64'];
const [PUBLISHER, NAME] = ['visualdocdir', 'visualdocdir'];
const WAIT_MINUTES = 15;

/** Platforms of a version in the answer of the Marketplace's extension query. */
export function marketplaceTargets(answer, version) {
  const versions = answer?.results?.[0]?.extensions?.[0]?.versions ?? [];
  return versions.filter((v) => v.version === version && (v.flags ?? '').split(/,\s*/).includes('validated')).map((v) => v.targetPlatform);
}

const get = (url, init = {}) => fetch(url, { ...init, signal: AbortSignal.timeout(30000) });

const STORES = [
  {
    name: 'VS Code Marketplace',
    token: 'VSCE_PAT',
    publish: (file) => ['vsce', ['publish', '--packagePath', file, '--skip-duplicate']],
    // 1: all versions, 2: files, 16: properties, 128: asset URLs; without a
    // token the answer has only what users see
    async isPublic(target, version) {
      const r = await get('https://marketplace.visualstudio.com/_apis/public/gallery/extensionquery', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Accept: 'application/json;api-version=7.2-preview.1' },
        body: JSON.stringify({ filters: [{ criteria: [{ filterType: 7, value: `${PUBLISHER}.${NAME}` }] }], flags: 147 }),
      });
      if (!r.ok) throw new Error(`HTTP ${r.status}`);
      return marketplaceTargets(await r.json(), version).includes(target);
    },
  },
  {
    name: 'Open VSX',
    token: 'OVSX_PAT',
    publish: (file) => ['ovsx', ['publish', file, '--skip-duplicate']],
    async isPublic(target, version) {
      const r = await get(`https://open-vsx.org/api/${PUBLISHER}/${NAME}/${target}/${version}`);
      if (r.status === 404) return false;
      if (!r.ok) throw new Error(`HTTP ${r.status}`);
      return true;
    },
  },
];

/** Asks until `check` is true or the time is over; a failed request is no answer: `undefined` if the last one failed. */
export async function until(check, minutes, sleep = (ms) => new Promise((r) => setTimeout(r, ms))) {
  for (let i = 0; ; i++) {
    let answered = true;
    try {
      if (await check()) return true;
    } catch (e) {
      answered = false;
      console.log(`  ${e.message}`);
    }
    if (i >= minutes * 2) return answered ? false : undefined;
    await sleep(30000);
  }
}

const unknown = (state) => (state === undefined ? ' (store not reachable, state unknown)' : '');

/** Uploads to one store in the order of TARGETS; returns what is not public. */
async function release(store, dir, version) {
  const missing = [];
  for (const target of TARGETS) {
    const [cmd, args] = store.publish(path.join(dir, `${NAME}-${version}-${target}.vsix`));
    console.log(`${store.name}: ${target}`);
    try {
      execFileSync(cmd, args, { stdio: 'inherit' });
    } catch {
      missing.push(`${target} (upload failed)`);
      continue;
    }
    const state = await until(() => store.isPublic(target, version), WAIT_MINUTES);
    if (state) console.log(`${store.name}: ${target} is public`);
    else missing.push(target + unknown(state));
  }
  return missing;
}

async function main([command, ...args]) {
  const [dir, version] = command === 'publish' ? args : [undefined, args[0]];
  if (!['publish', 'check'].includes(command) || !/^\d+\.\d+\.\d+$/.test(version ?? '')) {
    console.error('usage: stores.mjs publish <dir> <version> | check <version>');
    process.exit(2);
  }
  const stores = command === 'check' ? STORES : STORES.filter((s) => process.env[s.token] || console.log(`::warning::Secret ${s.token} missing – no ${s.name}`));
  // The stores do not depend on each other.
  const results = await Promise.all(
    stores.map(async (s) => {
      if (command === 'publish') return [s, await release(s, dir, version)];
      const missing = [];
      for (const t of TARGETS) {
        const state = await until(() => s.isPublic(t, version), 0);
        if (!state) missing.push(t + unknown(state));
      }
      return [s, missing];
    }),
  );
  for (const [s, missing] of results) {
    if (missing.length) console.log(`::error::${s.name}: ${version} not confirmed as public: ${missing.join(', ')} – see the publisher page of the store and its e-mails, then run this job again`);
    else console.log(`${s.name}: ${version} is public for ${TARGETS.join(', ')}`);
  }
  if (results.some(([, missing]) => missing.length)) process.exit(1);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main(process.argv.slice(2));
