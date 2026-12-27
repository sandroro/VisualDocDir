// Sample collection for the feature GIFs (DOC-004): requirements and tests
// of a brake assistant in a Git repository with two commits (tag v1.0 and
// a later state), so that every feature has something to show.

import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const u = (n) => `urn:uuid:5a3e0000-0000-4000-8000-${String(n).padStart(12, '0')}`;

function frag(dir, n, files) {
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, 'name.txt'), `${u(n)}\n`);
  for (const [f, t] of Object.entries(files)) fs.writeFileSync(path.join(dir, f), t);
}

const REQS = [
  [11, 'REQ-001!', 'Notbremsung', 'Das System muss bei einem drohenden Auffahrunfall selbstständig eine Notbremsung einleiten.'],
  [12, 'REQ-002!', 'Warnung', 'Das System muss den Fahrer vor der Notbremsung optisch und akustisch warnen.'],
  [13, 'REQ-003!', 'Abschaltbarkeit', 'Der Fahrer muss das System im Menü abschalten können.'],
];

function git(root, ...args) {
  execFileSync('git', ['-c', 'user.name=VisualDocDir', '-c', 'user.email=gif@example.invalid', '-c', 'commit.gpgsign=false', ...args], { cwd: root, stdio: 'ignore' });
}

export function makeSample(dir) {
  const root = path.join(dir, 'Bremsassistent');
  const req = path.join(root, 'Anfrdrngn');
  frag(req, 1, { 'type.txt': 'article\n', 'text.md': '# Bremsassistent – Anforderungen\n', 'meta.yaml': 'language: de_DE\n', 'default.xml.attrs.do': `echo 'xmlns:req="urn:visualdocdir:schema:requirement"'\n` });
  frag(path.join(req, '10_Einl'), 2, { 'text.md': '# Einleitung\n' });
  frag(path.join(req, '10_Einl/10_Txt'), 3, { 'text.md': 'Der Bremsassistent unterstützt den Fahrer in kritischen Situationen. Dieses Dokument beschreibt seine Anforderungen.\n' });
  frag(path.join(req, '20_Fnktnn'), 4, { 'text.md': '# Funktionen\n' });
  for (const [n, alias, short, text] of REQS) {
    frag(path.join(req, '20_Fnktnn', alias), n, { 'text.md': `${text}\n`, 'meta.yaml': `type: requirement\nshortText: ${short}\nreq:priority: must\n` });
  }
  // The warning refines the emergency braking.
  fs.writeFileSync(path.join(req, '20_Fnktnn/REQ-002!/relations.list'), `dd:${u(11)}?rel=refine\n`);
  frag(path.join(req, '30_Rndbdngngn'), 5, { 'text.md': '# Randbedingungen\n' });
  frag(path.join(req, '30_Rndbdngngn/10_Txt'), 6, { 'text.md': 'Das System arbeitet bei Geschwindigkeiten zwischen 10 und 80 km/h.\n' });

  const tst = path.join(root, 'Tsts');
  frag(tst, 21, { 'type.txt': 'article\n', 'text.md': '# Bremsassistent – Tests\n', 'meta.yaml': 'language: de_DE\n' });
  frag(path.join(tst, '10_Fhrtsts'), 22, { 'text.md': '# Fahrtests\n' });
  frag(path.join(tst, '10_Fhrtsts/TC-001!'), 31, { 'text.md': 'Auffahren auf ein stehendes Hindernis mit 50 km/h: das Fahrzeug bremst bis zum Stillstand.\n', 'meta.yaml': 'type: testcase\nshortText: Hindernis\n', 'relations.list': `dd:${u(11)}?rel=verify\n` });
  frag(path.join(tst, '10_Fhrtsts/TC-002!'), 32, { 'text.md': 'Warnton und Anzeige 1,5 s vor der Notbremsung.\n', 'meta.yaml': 'type: testcase\nshortText: Warnung\n' });
  frag(path.join(tst, '10_Fhrtsts/TC-003!'), 33, { 'text.md': 'Abschalten im Menü und Prüfung, dass keine Notbremsung erfolgt.\n', 'meta.yaml': 'type: testcase\nshortText: Abschalten\n' });

  // Source code implementing the emergency braking (TRC-006, DOC-005).
  fs.mkdirSync(path.join(root, 'src'), { recursive: true });
  fs.writeFileSync(
    path.join(root, 'src/notbremsung.c'),
    [
      '/* Notbremsung des Bremsassistenten.',
      ` * dd:${u(11)}?rel=implement`,
      ' */',
      '#include "bremse.h"',
      '',
      '/* Bremst voll, wenn die Zeit bis zum Aufprall zu klein ist. */',
      'void notbremsung_pruefen(const lage_t *lage)',
      '{',
      '    if (lage->ttc_ms < TTC_GRENZE_MS) {',
      '        bremse_anfordern(BREMSE_VOLL);',
      '    }',
      '}',
      '',
      'void warnung_ausgeben(const lage_t *lage)',
      '{',
      '    anzeige_warnung(lage->ttc_ms);',
      '}',
      '',
    ].join('\n'),
  );

  git(root, 'init', '-q');
  git(root, 'add', '-A');
  git(root, 'commit', '-q', '-m', 'Version 1.0');
  git(root, 'tag', 'v1.0');
  // Later state: a requirement changed, a relation added.
  fs.writeFileSync(path.join(req, '20_Fnktnn/REQ-001!/text.md'), 'Das System muss bei einem drohenden Auffahrunfall innerhalb von 200 ms selbstständig eine Notbremsung einleiten.\n');
  fs.writeFileSync(path.join(tst, '10_Fhrtsts/TC-002!/relations.list'), `dd:${u(12)}?rel=verify\n`);
  git(root, 'add', '-A');
  git(root, 'commit', '-q', '-m', 'Reaktionszeit, Test der Warnung');
  /** Extra content of single scenes; removed again before the next one. */
  const prepare = (scene) => {
    const chapter = path.join(req, '40_Btrb');
    if (scene === 'check') {
      frag(chapter, 41, { 'text.md': '# Betrieb\n' });
      frag(path.join(chapter, '10_Txt'), 42, { 'text.md': 'Vor der Fahrt:\n- <Sensor> reinigen\n- Anzeige prüfen, siehe REQ-002\n' });
    }
    if (scene === 'promote') {
      frag(chapter, 41, { 'text.md': '# Betrieb\n' });
      frag(path.join(chapter, '10_Txt'), 42, { 'text.md': 'Das System reagiert je nach Abstand:\n\n| Zeit bis zum Aufprall | Reaktion |\n|---|---|\n| unter 2,5 s | Warnung |\n| unter 1,0 s | Notbremsung |\n\nDie Zeiten gelten bei trockener Fahrbahn.\n' });
    }
    if (scene === 'compare') {
      fs.writeFileSync(path.join(req, '20_Fnktnn/REQ-002!/text.md'), 'Das System muss den Fahrer mindestens 1,5 s vor der Notbremsung optisch und akustisch warnen.\n');
      frag(path.join(req, '30_Rndbdngngn/20_Txt'), 43, { 'text.md': 'Bei Regen oder Schnee warnt das System früher.\n' });
    }
  };
  return { root, req, tst, u, prepare };
}
