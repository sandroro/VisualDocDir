#!/usr/bin/env node
// Writes a small DOORS module in the format of DocDir's gather-doors
// (one directory per module: M-<module>.json and O-<n>-<module>.json) for
// testing the DOORS connection without DOORS (IMP-006). The fields are the
// ones DocDir's import-doors reads (doorsModule.jq, doors.jq, doors-basics).
// Not a recording of a real DOORS export.
//
//   node tools/doors-sample/make-sample.mjs <out dir> [module id]

import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const out = process.argv[2];
if (!out) {
  console.error('usage: make-sample.mjs <out dir> [module id]');
  process.exit(1);
}
const mod = process.argv[3] ?? '00013b04';
const db = '4f2a7c10';
const url = (kind, n) => `doors://doors.example:36677/?version=2&prodID=0&urn=urn:telelogic::1-${db}-${kind}-${n ? `${n}-` : ''}${mod}`;

const dir = join(out, mod);
mkdirSync(dir, { recursive: true });
const write = (name, value) => writeFileSync(join(dir, name), JSON.stringify(value, null, 2) + '\n');

write(`M-${mod}.json`, {
  'Modul URL': url('M'),
  Name: 'Lastenheft Beispiel',
  E_Doc_Title: 'Lastenheft Beispielsystem',
  'Created By': 'anna.beispiel',
  'Created On': '2026-10-01',
  DD_Language: 'de_DE',
  E_Author: 'Anna Beispiel',
  E_Author_date: '2026-10-01',
  E_Issue: '01.00',
  E_Doc_Nr: 'LH-0001',
  E_Doc_Nr_SAP: 'P-4711',
});

const objects = [
  { n: 1, nr: '1', heading: 'Einleitung', text: '' },
  { n: 2, nr: '1.0-1', heading: '', text: 'Dieses Lastenheft beschreibt das Beispielsystem.' },
  { n: 3, nr: '2', heading: 'Anforderungen', text: '' },
  { n: 4, nr: '2.0-1', heading: '', text: 'Das System muss Daten aus DOORS anzeigen.', short: 'LH-REQ-1', links: [6] },
  { n: 5, nr: '2.0-2', heading: '', text: 'Das System soll offline arbeiten.', short: 'LH-REQ-2' },
  { n: 6, nr: '3', heading: 'Begriffe', text: '' },
];
// DOORS exports heading and text as RTF.
const rtf = (t) => String.raw`{\rtf1\ansi\deff0{\fonttbl{\f0 Arial;}}\f0\fs20 ` + t + String.raw`\par}`;
for (const o of objects) {
  write(`O-${o.n}-${mod}.json`, {
    'Object URL': url('O', o.n),
    'Object Number': o.nr,
    'Object Heading': o.heading ? rtf(o.heading) : null,
    'Object Text': o.text ? rtf(o.text) : null,
    'Absolute Number': o.n,
    'Short Text': o.short ?? '',
    'Object Identifier': `LH-${o.n}`,
    'Created By': 'anna.beispiel',
    'Created On': '2026-10-02',
    'Object URL of Out-Links': (o.links ?? []).map((t) => url('O', t)),
    TableType: ['TableNone'],
  });
}
console.log(`DOORS sample module ${mod} with ${objects.length} objects in ${dir}`);
