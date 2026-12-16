// Unit tests of the Jira import helpers (IMP-002, IMP-003, IMP-005).
// Run: npm test (compiles src to out first).
import assert from 'node:assert/strict';
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { test } from 'node:test';

import lib from '../out/importlib.js';

const src = {
  name: 'Jira',
  kind: 'jira',
  url: 'https://jira.example.org:8443/jira',
  jql: 'project = ABC',
  auth: 'password',
  user: 'anna',
};

test('netrc for user and password, quoted', () => {
  assert.equal(lib.netrcFor(src, { secret: 'p "a" s\\s' }), 'machine jira.example.org\nlogin "anna"\npassword "p \\"a\\" s\\\\s"\n');
  assert.equal(lib.netrcFor({ ...src, auth: 'token' }, { secret: 't' }), null);
  assert.throws(() => lib.netrcFor(src, {}), /required/);
  assert.throws(() => lib.netrcFor(src, { secret: 'a\nmachine evil' }), /line break/);
});

test('curlrc with token, certificates and proxy', () => {
  const rc = lib.curlrcFor(
    { ...src, auth: 'token', caFile: 'certs/ca.pem', clientCert: '/c/cert.pem', clientKey: '/c/key.pem', proxy: 'http://proxy:3128', noProxy: 'localhost' },
    { secret: 'tok', keyPassphrase: 'pp' },
    (f) => `/secrets/${f.split('/').pop()}`,
  );
  assert.match(rc, /^header = "Authorization: Bearer tok"$/m);
  assert.match(rc, /^cacert = "\/secrets\/ca.pem"$/m);
  assert.match(rc, /^cert = "\/secrets\/cert.pem"$/m);
  assert.match(rc, /^key = "\/secrets\/key.pem"$/m);
  assert.match(rc, /^pass = "pp"$/m);
  assert.match(rc, /^proxy = "http:\/\/proxy:3128"$/m);
  assert.match(rc, /^noproxy = "localhost"$/m);
  assert.match(rc, /^fail-with-body$/m);
  // Basic auth: no token header in the curlrc (the netrc carries the password).
  assert.doesNotMatch(lib.curlrcFor(src, { secret: 'pw' }, (f) => f), /Authorization|pw/);
  assert.throws(() => lib.curlrcFor({ ...src, auth: 'token' }, {}, (f) => f), /token/);
});

test('source validation', () => {
  assert.deepEqual(lib.validateSource(src), []);
  assert.equal(lib.validateSource({ ...src, url: 'ftp://x' }).length, 1);
  assert.equal(lib.validateSource({ ...src, user: undefined }).length, 1);
  assert.equal(lib.validateSource({ ...src, name: '../x', jql: ' ' }).length, 2);
});

test('progress of gather-jira', () => {
  assert.deepEqual(lib.parseProgress('Gather JIRA (https://j/rest/api/2): page 2/4 (2)'), { start: 2, total: 4, page: 2 });
  assert.equal(lib.parseProgress('curl: (22) The requested URL returned error: 401'), null);
});

test('import inputs of a collection flake', () => {
  const flake = [
    '    docdir.url = "github:HENSOLDT-MDS-Division/DocDir/abc";',
    '    # vdd:imports:begin',
    '    jira-JiraDemo = { url = "git+https://h/r.git?ref=data/jira-JiraDemo"; flake = false; }; # vdd:import branch',
    '    jira-Ops = { url = "path:./.vdd/import/Ops/data"; flake = false; }; # vdd:import local',
    '    # vdd:imports:end',
  ].join('\n');
  assert.deepEqual(
    lib.flakeImports(flake).map((i) => [i.input, i.kind, i.alias, i.storage]),
    [
      ['jira-JiraDemo', 'jira', 'JiraDemo', 'branch'],
      ['jira-Ops', 'jira', 'Ops', 'local'],
    ],
  );
  assert.equal(lib.docdirUrl(flake), 'github:HENSOLDT-MDS-Division/DocDir/abc');
  assert.match(lib.toolFlake('github:x/y'), /docdir\.url = "github:x\/y";/);
});

test('DOORS sources: DocDir gather service or own gather-doors', () => {
  const service = { name: 'Lastenheft', kind: 'doors', auth: 'none' };
  assert.deepEqual(lib.validateSource(service), []);
  assert.equal(lib.gathersDoors(service), false);
  assert.equal(lib.needsSecret(service), false);
  const own = { ...service, dataserver: '36677@doors.example', licenseserver: '19353@lic.example', user: 'anna', modules: ['00013b04,/Projekt,Lastenheft'] };
  assert.deepEqual(lib.validateSource(own), []);
  assert.equal(lib.needsSecret(own), true);
  assert.equal(lib.modulesCsv(own.modules), '00013b04,/Projekt,Lastenheft\n');
  assert.equal(lib.validateSource({ ...own, licenseserver: undefined, modules: ['kaputt'] }).length, 2);
  assert.equal(lib.netrcFor(own, { secret: 'x' }), null);
});

test('DOORS display copy: alias and merged meta parts', () => {
  const wd = fs.mkdtempSync(path.join(os.tmpdir(), 'vdd-doors-'));
  fs.writeFileSync(path.join(wd, 'name.txt'), 'urn:telelogic::1-a-M-1');
  fs.mkdirSync(path.join(wd, '001-000'));
  fs.writeFileSync(path.join(wd, '001-000', 'meta.json.1'), '{"shortName":"LH-1","date":"2026-10-02"}');
  fs.writeFileSync(path.join(wd, '001-000', 'meta.json.2'), '{"date":"2026-10-03"}');
  fs.writeFileSync(path.join(wd, '001-000', 'redo.target'), 'meta.json');
  lib.prepareDoorsDisplay(wd, 'Lastenheft');
  assert.equal(fs.readFileSync(path.join(wd, 'alias.txt'), 'utf8'), 'Lastenheft');
  assert.deepEqual(JSON.parse(fs.readFileSync(path.join(wd, '001-000', 'meta.json'), 'utf8')), { shortName: 'LH-1', date: '2026-10-03' });
  assert.deepEqual(fs.readdirSync(path.join(wd, '001-000')), ['meta.json']);
  fs.rmSync(wd, { recursive: true, force: true });
});

test('imported documents build as their import (IMP-004)', () => {
  assert.equal(lib.buildAlias(String.raw`C:\Projekte\Coll\.vdd\import\Tickets\workdir\DEMO`, 'DEMO'), 'Tickets');
  assert.equal(lib.buildAlias('/home/u/Coll/.vdd/import/Lastenheft/workdir/LH', 'LH'), 'Lastenheft');
  assert.equal(lib.buildAlias('/home/u/Coll/Anfrdrngn', 'Anfrdrngn'), 'Anfrdrngn');
});

test('host paths of data branches are replaced for containers', () => {
  const flake = [
    '    # vdd:imports:begin',
    '    jira-Tickets = { url = "path:./.vdd/import/Tickets/data"; flake = false; }; # vdd:import local',
    '    doors-LH = { url = "git+file://C:/Projekte/Coll?ref=data/doors-LH"; flake = false; }; # vdd:import branch',
    '    jira-Ops = { url = "git+https://git.example/coll?ref=data/jira-Ops"; flake = false; }; # vdd:import branch',
    '    # vdd:imports:end',
    '',
  ].join('\n');
  const out = lib.containerFlake(flake);
  assert.ok(out.includes('doors-LH = { url = "path:./.vdd/import/LH/data"; flake = false; }; # vdd:import branch'));
  assert.ok(out.includes('git+https://git.example/coll?ref=data/jira-Ops'));
  assert.ok(!out.includes('C:/Projekte'));
  assert.equal(lib.containerFlake('x = 1;\n'), 'x = 1;\n');
});
