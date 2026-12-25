// dd:urn:uuid:620016cf-c942-4d23-8e1c-000f010b8cc7?rel=verify
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { PINS, REPO, addRelease, addToChangelog, attestationArgs, checkLocks, compareVersions, currentPin, imageRun, narHash, newestTag, parseRaw, raisePins } from './update.mjs';

const root = new URL('../../', import.meta.url);
const read = (f) => fs.readFileSync(new URL(f, root), 'utf8');
const [a, b, c] = ['a', 'b', 'c'].map((x) => x.repeat(40));
const old = currentPin(read('.github/actions/docdir/action.yml'));
const u = { version: '9.8.7', commit: c, digest: `sha256:${'d'.repeat(64)}`, old };

test('newest tag: numeric order, peeled commit, only vX.Y.Z', () => {
  const tags = [`${a}\trefs/tags/v1.9.0`, `${a}\trefs/tags/v1.10.0`, `${b}\trefs/tags/v1.10.0^{}`, `${c}\trefs/tags/v2`, `${c}\trefs/tags/v3.0.0-rc1`, `${c}\trefs/tags/v3.0.0$(id)`, `${c}\trefs/tags/x/v4.0.0`];
  assert.deepEqual(newestTag(tags.join('\n')), { version: '1.10.0', commit: b });
  assert.equal(newestTag(''), undefined);
  assert.ok(compareVersions('1.10.0', '1.9.9') > 0);
});

test('image: only a successful run for the tag in the fork itself', () => {
  const run = { event: 'push', head_branch: 'v1.1.0', head_sha: a, conclusion: 'success', updated_at: '2026-01-02', head_repository: { full_name: REPO } };
  assert.equal(imageRun([{ ...run, updated_at: '2026-01-03' }, run], '1.1.0', a), run);
  const released = { ...run, event: 'workflow_dispatch' };
  assert.equal(imageRun([released], '1.1.0', a), released);
  for (const bad of [{ event: 'pull_request' }, { event: 'schedule' }, { head_branch: 'main' }, { head_sha: b }, { conclusion: 'failure' }, { head_repository: { full_name: 'x/DocDir' } }]) {
    assert.equal(imageRun([{ ...run, ...bad }], '1.1.0', a), undefined, JSON.stringify(bad));
  }
});

test('attestation: workflow, tag and commit are fixed', () => {
  const args = attestationArgs(u).join(' ');
  for (const part of [
    `verify oci://ghcr.io/sandroro/docdir@${u.digest} --repo ${REPO}`,
    `--signer-workflow ${REPO}/.github/workflows/image.yml`,
    '--source-ref refs/tags/v9.8.7',
    `--source-digest ${c}`,
    '--deny-self-hosted-runners',
  ]) assert.ok(args.includes(part), part);
});

test('every pinned file is raised, nothing of the old version stays', () => {
  for (const f of PINS) {
    const text = raisePins(read(f), u);
    assert.notEqual(text, read(f), f);
    for (const x of [old.commit, old.commit.slice(0, 7), old.digest]) assert.ok(!text.includes(x), `${f}: ${x}`);
  }
  const { version, commit, digest } = currentPin(raisePins(read('.github/actions/docdir/action.yml'), u));
  assert.deepEqual({ version, commit, digest }, { version: u.version, commit: u.commit, digest: u.digest });
});

test('changelog: into the open section or a new one', () => {
  assert.match(addToChangelog('# C\n\n## Unveröffentlicht\n\n- x\n\n## 1.0 – d\n', u), /## Unveröffentlicht\n\n- DocDir 9\.8\.7 .*\n- x\n/);
  assert.match(addToChangelog('# C\n\n## 1.0 – d\n', u), /# C\n\n## Unveröffentlicht\n\n- DocDir 9\.8\.7 .*\n\n## 1\.0 – d\n/);
});

test('releases: the current version is the last line, a new one follows', () => {
  const text = read('crates/vdd-core/src/docdir-releases.txt');
  assert.ok(text.endsWith(`\n${old.version} ${old.commit}\n`));
  assert.equal(addRelease(text, u), `${text}9.8.7 ${c}\n`);
});

test('locks: the collection lock follows, other changes are refused', () => {
  const before = read('flake.lock');
  const now = { ...u, commit: old.commit };
  const coll = JSON.parse(read('crates/vdd-core/src/collection.flake.lock')).nodes;
  const facts = { narHash: coll.docdir.locked.narHash, nixpkgs: coll.nixpkgs.locked };
  assert.equal(checkLocks(before, before, now, facts), read('crates/vdd-core/src/collection.flake.lock'));
  const change = (f) => {
    const l = JSON.parse(before);
    f(l.nodes, l.nodes[l.nodes.root.inputs.docdir]);
    return () => checkLocks(before, JSON.stringify(l), now, facts);
  };
  assert.throws(change((n) => { n['flake-parts'].locked.rev = a; }), /flake-parts changed/);
  assert.throws(change((n) => { n.extra = { locked: {} }; }), /extra changed/);
  assert.throws(change((n, d) => { d.locked.owner = 'x'; }), /another DocDir/);
  assert.throws(change((n, d) => { d.locked.rev = a; }), /another DocDir/);
  assert.throws(change((n, d) => { d.inputs.evil = 'nixpkgs'; }), /other inputs/);
  assert.throws(change((n, d) => { d.locked.narHash = 'sha256-x'; }), /narHash/);
  assert.throws(change((n, d) => { n[d.inputs.nixpkgs].locked.rev = a; }), /own lock/);
  assert.throws(change((n, d) => { n[d.inputs.nixpkgs].locked.owner = 'x'; }), /not NixOS/);
});

test('narHash is the hash of nix', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'nar-'));
  fs.mkdirSync(path.join(dir, 'B'));
  fs.writeFileSync(path.join(dir, 'B', 'run.sh'), '#!/bin/sh\n', { mode: 0o755 });
  fs.writeFileSync(path.join(dir, 'a'), 'text\n', { mode: 0o644 });
  fs.symlinkSync('a', path.join(dir, 'link'));
  // nix hash path <dir>
  assert.equal(narHash(dir), 'sha256-XQUG+xRg/KiXz4/au8P1P28W00EATbruqZ8PMf9OCiM=');
});

test('raw diff', () => {
  assert.deepEqual([...parseRaw(`:100644 100755 ${a} ${b} M\0x y\0`)], [['x y', { from: '100644', to: '100755', id: b, status: 'M' }]]);
  assert.throws(() => parseRaw('x\0y\0'), /unexpected/);
});
