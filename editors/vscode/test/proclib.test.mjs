// Unit tests of the offline rules (ENV-006), the same cases as vdd-core proc.rs.
// Run: npm test (compiles src to out first).
// dd:urn:uuid:b851028e-b685-4e83-bb0e-826b25333da8?rel=verify
import assert from 'node:assert/strict';
import { test } from 'node:test';

import lib from '../out/proclib.js';

const run = (program, args) => lib.check(program, args, 'local', true);

test('online every command runs as given', () => {
  assert.deepEqual(lib.check('git', ['fetch'], 'network', false), ['fetch']);
});

test('a DocDir import runs as given, also offline', () => {
  const args = ['run', '--rm', 'nixos/nix', 'sh', '-c', 'gather'];
  assert.deepEqual(lib.check('docker', args, 'import', true), args);
  assert.deepEqual(lib.check('git', ['fetch', 'origin', 'x'], 'import', true), ['fetch', 'origin', 'x']);
});

test('network commands and tools are refused', () => {
  assert.throws(() => lib.check('sh', ['-c', 'x'], 'network', true), lib.OfflineError);
  assert.throws(() => run('curl', ['https://example.org']), /network tool/);
  assert.throws(() => run('C:\\Tools\\ssh.exe', ['host']), /network tool/);
});

test('git: remotes refused, local commands unchanged', () => {
  assert.throws(() => run('git', ['fetch', 'origin']), /remote/);
  assert.throws(() => run('git', ['-C', '/x', '-c', 'a=b', 'push']), /remote/);
  assert.throws(() => run('git', ['--git-dir', '/x/.git', 'pull']), /remote/);
  assert.throws(() => run('git', ['remote', 'update']), /remote/);
  assert.throws(() => run('git', ['archive', '--remote=ssh://h/r', 'HEAD']), /remote/);
  for (const ok of [['mv', 'a', 'b'], ['remote', 'get-url', 'origin'], ['--git-dir', '/x', 'commit-tree', 't', '-m', 'm'], ['cat-file', 'blob', 'r:f']]) {
    assert.deepEqual(run('git', ok), ok);
  }
});

test('docker: containers without network, no pulls or remote daemons', () => {
  assert.deepEqual(run('docker', ['run', '--rm', '-v', 'a:/b', 'img', 'sh', '-c', 'x']), ['run', '--network', 'none', '--pull', 'never', '--rm', '-v', 'a:/b', 'img', 'sh', '-c', 'x']);
  assert.deepEqual(run('docker', ['run', '--network=none', '--pull', 'never', 'img']), ['run', '--network=none', '--pull', 'never', 'img']);
  assert.throws(() => run('docker', ['run', '--network', 'host', 'img']), /--network host/);
  assert.throws(() => run('docker', ['run', '--pull=always', 'img']), /--pull always/);
  assert.throws(() => run('docker', ['pull', 'nixos/nix']), /may use the network/);
  assert.throws(() => run('docker', ['-H', 'tcp://build:2375', 'run', 'img']), /other Docker daemons/);
  assert.throws(() => lib.check('docker', ['kill', 'c'], 'local', true, 'ssh://build'), /DOCKER_HOST/);
  assert.deepEqual(lib.check('docker', ['kill', 'c'], 'local', true, 'npipe:////./pipe/docker_engine'), ['kill', 'c']);
});

test('nix: offline without substituters and remote builders', () => {
  assert.deepEqual(run('nix', ['build', 'path:/x#a']), ['--offline', '--option', 'substituters', '', '--option', 'builders', '', 'build', 'path:/x#a']);
});

test('offline environment: no proxies, Git only local', () => {
  const env = lib.offlineEnv({ PATH: '/bin', HTTPS_PROXY: 'http://p:3128', https_proxy: 'x', Http_Proxy: 'y', npm_config_https_proxy: 'z', NO_PROXY: 'h' });
  assert.deepEqual(env, { PATH: '/bin', GIT_ALLOW_PROTOCOL: 'file', GIT_TERMINAL_PROMPT: '0' });
});

test('URLs and files', () => {
  assert.ok(lib.isUrl('https://example.org'));
  assert.ok(lib.isUrl('doors://server/x'));
  assert.ok(!lib.isUrl('C:\\Docs\\a.pdf'));
  assert.ok(!lib.isUrl('/home/a/b.html'));
  assert.ok(!lib.isUrl('file:///home/a/b.html'));
});
