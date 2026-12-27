// Scenes of the feature GIFs (DOC-004): each one shows one feature in the
// real editor (standalone app) on the sample collection. `id` is the file
// name in editors/vscode/images/features; the manual names it in
// `animation.txt` next to the poster `object.png`.

const enc = encodeURIComponent;
const edit = (dir) => `/edit?doc=${enc(dir)}`;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export const SCENES = [
  {
    id: 'editor',
    async run(r, s) {
      await r.open('/');
      await r.caption('Dokumente des Ordners – ein Klick öffnet den visuellen Editor');
      await r.frame(900);
      await r.click('.docs a', 'Anforderungen', { wait: 1400 });
      await r.overlay();
      await r.caption('Das Dokument als fortlaufender Text – jedes Element ist ein DocDir-Fragment');
      await r.hold(1400);
      await r.click('#editor p', 'im Menü abschalten', { where: 'end' });
      await r.key('End', 100);
      await r.caption('Schreiben wie in einem Textdokument');
      await r.type(' Der Zustand wird im Kombiinstrument angezeigt.');
      await r.hold(600);
      await r.caption('Gespeichert wird in text.md des Fragments – UTF-8, LF, Git-freundlich');
      await r.hold(1600);
    },
  },
  {
    id: 'structure',
    async run(r, s) {
      await r.open(edit(s.req));
      // Randbedingungen: a level ordered by number prefixes (10_Txt …), so
      // moving renames directories; requirements (REQ-001! …) sort by name.
      await r.click('#editor p', 'zwischen 10 und 80 km/h', { where: 'end' });
      await r.key('End', 100);
      await r.caption('Strg+Eingabe: neues Fragment danach – Verzeichnis, Name und UUID legt VisualDocDir an');
      await r.hold(900);
      await r.key('Ctrl+Enter', 700);
      await r.caption('Im Anlege-Dialog Typ, Name und Metadaten wählen – oder einfach übernehmen');
      await r.hold(1200);
      await r.click('.vdd-overlay button', 'Anlegen', { wait: 1200 });
      await r.overlay();
      await r.caption('Gleich weiterschreiben');
      // The new fragment holds a placeholder "…" with the cursor in it.
      await r.key('End', 50);
      await r.key('Shift+Home', 100);
      await r.type('Bei Regen oder Schnee warnt das System früher.');
      await r.hold(800);
      await r.caption('Alt+↑ verschiebt das Fragment – die Verzeichnisse werden mit git mv umbenannt');
      await r.hold(700);
      await r.key('Alt+ArrowUp', 1400);
      await r.overlay();
      await r.hold(1400);
    },
  },
  {
    id: 'link',
    async run(r, s) {
      await r.open(edit(s.tst));
      await r.click('#editor p', 'keine Notbremsung erfolgt', { where: 'end' });
      await r.key('End', 100);
      await r.type(' Siehe ');
      await r.caption('Strg+K: Link auf ein Element – Suche über alle Dokumente');
      await r.key('Ctrl+k', 700);
      await r.type('Abschalt');
      await sleep(600);
      await r.frame(500);
      await r.click('.vdd-picker .vdd-result', 'Abschaltbarkeit', { wait: 900 });
      await r.caption('Der Link zeigt den sprechenden Namen – in der Datei steht dd:urn:uuid:…');
      await r.hold(2200);
    },
  },
  {
    // CHK-006, CHK-007: what DocDir reads differently, and suggestions.
    id: 'check',
    async run(r, s) {
      await r.open(edit(s.req));
      await r.caption('Dokument ▸ Dokument prüfen…: alle Probleme auf einen Blick');
      await r.frame(300);
      await r.click('[data-tool="document"]');
      await r.click('.vdd-menu button', 'Dokument prüfen', { wait: 900 });
      await r.hold(1600);
      await r.caption('Ein Klick springt zum Element');
      await r.click('.vdd-check-entry', 'Aufzählung', { wait: 1500 });
      await r.overlay();
      await r.caption('DocDir läse die Liste als Fließtext, und <Sensor> ließe den Build abbrechen');
      await r.hold(1600);
      await r.click('.vdd-text-banner button', 'Reparieren', { wait: 1800 });
      await r.overlay();
      await r.caption('Repariert – der Text sagt dasselbe, DocDir versteht ihn jetzt');
      await r.hold(1200);
      await r.caption('Vorschläge zeigen, was besser ginge: aus der ID wird ein Link');
      await r.click('.vdd-suggestion button', 'Verlinken', { wait: 1800 });
      await r.hold(1600);
    },
  },
  {
    // STR-018 from the suggestion (CHK-007).
    id: 'promote',
    async run(r, s) {
      await r.open(`${edit(s.req)}&focus=${enc(`${s.req}/40_Btrb/10_Txt`)}`);
      await r.wait(1000);
      await r.caption('Tabelle im Fließtext: Als eigenes Element bekommt sie Beschriftung, Nummer und Links');
      await r.hold(900);
      await r.click('.vdd-suggestion button', 'In eigenes Fragment', { wait: 900 });
      await r.caption('Der Dialog zeigt, welche Elemente entstehen');
      await r.type('Reaktion nach Abstand');
      await sleep(700);
      await r.frame(900);
      await r.click('.vdd-dialog button', 'Umwandeln', { wait: 2500 });
      await r.overlay();
      await r.caption('Text davor, Tabelle, Text danach – drei Elemente in derselben Reihenfolge');
      await r.hold(1600);
    },
  },
  {
    // COL-004: comparison of two Git states.
    id: 'compare',
    async run(r, s) {
      await r.open(edit(s.req));
      await r.caption('Alt+G: Änderungen vergleichen – hier der Arbeitsstand mit dem letzten Commit');
      await r.frame(300);
      await r.key('Alt+g', 1500);
      await r.hold(1600);
      await r.caption('Jeder Commit, Tag oder Branch lässt sich wählen');
      await r.click('.vdd-compare-from', null, { wait: 900 });
      await r.click('.vdd-compare-pick .vdd-result', 'v1.0', { wait: 1500 });
      await r.hold(1400);
      await r.caption('Nebeneinander: links der alte, rechts der neue Stand');
      await r.click('.vdd-compare-bar button', 'Nebeneinander', { wait: 700 });
      await r.hold(2000);
    },
  },
  {
    id: 'graph',
    async run(r, s) {
      await r.open(`${edit(s.tst)}&focus=${enc(`${s.tst}/10_Fhrtsts/TC-002!`)}`);
      await r.click('#editor p', 'Warnton und Anzeige', { where: 'end' });
      await r.caption('Traceability ▸ Relationsgraph: Relationen im UML-Stil, über Dokumente hinweg');
      await r.click('[data-tool="trace"]');
      await r.click('.vdd-menu button', 'Relationsgraph', { wait: 1200 });
      await r.hold(1200);
      await r.caption('Element auf ein anderes ziehen: neue Relation');
      await r.drag('.vdd-node', 'Warnung', '.vdd-node', 'Notbremsung');
      await sleep(400);
      await r.frame(500);
      await r.click('.vdd-menu button', 'verify', { wait: 1500 });
      await r.caption('Geschrieben in relations.list des Testfalls – rückgängig mit Strg+Z');
      await r.hold(2200);
    },
  },
  {
    id: 'matrix',
    async run(r, s) {
      await r.open(edit(s.req));
      await r.caption('Trace-Matrix: Anforderungen gegen Tests');
      await r.click('[data-tool="trace"]');
      await r.click('.vdd-menu button', 'Trace-Matrix', { wait: 1200 });
      await r.page.eval(`(() => {
        const set = (sel, v) => { sel.value = v; sel.dispatchEvent(new Event('change')); };
        const docs = [...document.querySelectorAll('[data-scope="document"]')];
        const types = [...document.querySelectorAll('[data-scope="type"]')];
        set(types[0], 'requirement');
        set(docs[1], 'Tsts');
        set(types[1], 'testcase');
      })()`);
      await sleep(900);
      await r.frame(800);
      await r.caption('Nicht abgedeckte Anforderungen sind rot hinterlegt – ein Klick springt hin');
      await r.move(await r.at('.vdd-matrix th.vdd-uncovered'), 14);
      await r.hold(2400);
    },
  },
  {
    // DOC-005: traceability in source code, recorded in the standalone app's source editor (PLT-007).
    id: 'code',
    async run(r, s) {
      await r.open(`${edit(s.req)}&focus=${enc(`${s.req}/20_Fnktnn/REQ-001!`)}`);
      await r.caption('Traceability im Quellcode: Kommentare verweisen mit dd:-Links auf Anforderungen');
      await r.hold(1400);
      await r.click('.vdd-code-refs');
      await r.caption('</> am Element: die Code-Stellen, die es umsetzen');
      await r.hold(1600);
      // The menu entry opens the source editor in its own window; the recording shows it in place.
      await r.open(`/source?path=${enc(`${s.root}/src/notbremsung.c`)}&line=1`);
      await r.caption('Quelltext-Editor: hinter dem Link steht der Name der Anforderung');
      await r.hold(1400);
      await r.click('.t-link', null, { where: 'center', wait: 700 });
      await r.caption('An der Schreibmarke: die Anforderung im Wortlaut – F12 springt ins Dokument');
      await r.hold(1800);
      // New link above warnung_ausgeben: type dd: and pick the requirement.
      await r.page.eval(`(() => { const l = [...document.querySelectorAll('.cm-line')].find((x) => x.textContent.startsWith('void warnung_ausgeben')); document.querySelector('.cm-content').focus(); getSelection().collapse(l, 0); })()`);
      await r.key('Enter', 100);
      await r.key('ArrowUp', 100);
      await r.frame(200);
      await r.caption('dd: tippen – Vervollständigung über alle Elemente der Collection');
      await r.type('// dd:');
      await sleep(900);
      await r.frame(400);
      await r.type('Warn');
      await sleep(900);
      await r.frame(500);
      await r.key('Enter', 900);
      await r.caption('Die Relation ist vorbelegt (implement) – überschreiben oder übernehmen');
      await r.hold(1400);
      // Keep "implement".
      await r.key('End', 200);
      await r.caption('Strg+S speichert – der Code-Index ist sofort aktuell');
      await r.key('Ctrl+s', 900);
      await r.hold(1200);
      await r.open(`${edit(s.req)}&focus=${enc(`${s.req}/20_Fnktnn/REQ-002!`)}`);
      await r.caption('Die Warnung zeigt jetzt ihre Code-Stelle – Dokument und Code bleiben verbunden');
      // REQ-002's counter is the second one in the document.
      await r.page.eval(`document.querySelectorAll('.vdd-code-refs')[1]?.setAttribute('data-gif', 'req2')`);
      await r.click('[data-gif="req2"]', null, { wait: 600 });
      await r.hold(2200);
    },
  },
  {
    id: 'diff',
    async run(r, s) {
      await r.open(edit(s.req));
      await r.caption('Traceability-Diff: was hat sich seit Version 1.0 geändert?');
      await r.click('[data-tool="trace"]');
      await r.click('.vdd-menu button', 'Traceability-Diff', { wait: 900 });
      await r.hold(1200);
      await r.caption('Gegenüber einem Tag, Branch oder Commit vergleichen');
      await r.page.eval(`(() => { const i = document.querySelector('[data-control="rev"]'); i.value = ''; })()`);
      await r.click('[data-control="rev"]');
      await r.type('v1.0');
      await r.click('[data-action="compare"]', null, { wait: 1500 });
      await r.caption('Neue Relationen und solche, deren Ziel sich geändert hat – z. B. für einen Pull-Request');
      await r.hold(2600);
    },
  },
];
