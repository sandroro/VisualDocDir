// Traceability views (TRC-001 … TRC-005, TRC-007 … TRC-010, REF-012):
// relation graph in UML style with editing by dragging and export as
// PlantUML, trace matrix, impact analysis, coverage overview, traceability
// diff, relation counts at the element and filter controls. Computation is
// the server's (vdd/trace*, vdd/plan*Relation); this module only renders.
//
// dd:urn:uuid:354e8a14-62be-4731-b1bd-9594f37bb3e5?rel=implement
// dd:urn:uuid:6ee1dd90-e077-450e-9151-cb8305af4030?rel=implement
// dd:urn:uuid:493cd5c5-ea6c-4e73-b326-d2cba92723c2?rel=implement
// dd:urn:uuid:edcbdcbc-67cd-4174-aca2-cfdeef5877dc?rel=implement

import { confirm, h, menu, modal, prompt, toast } from './dialog';
import type { Ctx } from './features';
import { pickTarget } from './picker';
import * as rpc from './rpc';
import type { DocFragment } from './types';

export interface TraceFilter {
  rels: string[];
  kinds: string[];
  types: string[];
  documents: string[];
  views: string[];
  links: boolean;
}

export interface TraceNode {
  urn: string | null;
  name: string;
  aliasPath: string;
  document: string | null;
  kind: string;
  metaType: string | null;
  shortName: string | null;
  dir: string;
}

export interface TraceEdge {
  from: number;
  to: number;
  rel: string;
  kind: string;
  file: string;
  line: number;
  suspect: boolean;
  pinnedRev: string | null;
  currentRev: string | null;
}

interface TraceGraph {
  nodes: TraceNode[];
  levels: number[];
  edges: TraceEdge[];
  truncated: boolean;
}

interface Facets {
  rels: string[];
  kinds: string[];
  types: string[];
  documents: string[];
  views: string[];
}

type Direction = 'in' | 'out' | 'both';

export function emptyFilter(): TraceFilter {
  return { rels: [], kinds: [], types: [], documents: [], views: [], links: false };
}

let facetsCache: Promise<Facets> | null = null;

/** Values for the filter controls; refreshed after reloads of the document. */
export function facets(fresh = false): Promise<Facets> {
  if (fresh || !facetsCache) facetsCache = rpc.call<Facets>('vdd/traceFacets', {}).catch(() => ({ rels: [], kinds: [], types: [], documents: [], views: [] }));
  return facetsCache;
}

export function resetFacets(): void {
  facetsCache = null;
}

/** Display name of an element kind. */
function kindLabel(t: Ctx['t'], k: string): string {
  const m: Record<string, [string, string]> = {
    document: ['Document', 'Dokument'],
    section: ['Section', 'Abschnitt'],
    text: ['Text', 'Text'],
    figure: ['Figure', 'Abbildung'],
    image: ['Image', 'Bild'],
    diagram: ['Diagram', 'Diagramm'],
    table: ['Table', 'Tabelle'],
    'table-row': ['Table row', 'Tabellenzeile'],
    'list-item': ['List item', 'Listenpunkt'],
    reference: ['Inclusion', 'Einbindung'],
    generated: ['Generated', 'Generiert'],
  };
  const v = m[k];
  return v ? t(v[0], v[1]) : k;
}

/**
 * Filter controls (REF-012): one select per dimension ("all" or one value);
 * `onChange` is called with the updated filter.
 */
export async function filterBar(ctx: { t: Ctx['t'] }, filter: TraceFilter, onChange: () => void, opts: { rels?: boolean; links?: boolean } = {}): Promise<HTMLElement> {
  const { t } = ctx;
  const f = await facets();
  const bar = h('div', { class: 'vdd-trace-filter' });
  const select = (label: string, key: keyof Omit<TraceFilter, 'links'>, values: string[], show: (v: string) => string = (v) => v) => {
    if (!values.length) return;
    const s = h('select', { 'data-filter': key });
    s.append(h('option', { value: '' }, t('all', 'alle')));
    for (const v of values) s.append(h('option', { value: v }, show(v)));
    s.value = filter[key][0] ?? '';
    s.addEventListener('change', () => {
      filter[key] = s.value ? [s.value] : [];
      onChange();
    });
    bar.append(h('label', {}, label, s));
  };
  if (opts.rels !== false) select(t('Relation', 'Relation'), 'rels', f.rels);
  select(t('Type', 'Typ'), 'types', f.types);
  select(t('Kind', 'Elementart'), 'kinds', f.kinds, (k) => kindLabel(t, k));
  select(t('Document', 'Dokument'), 'documents', f.documents);
  select('View', 'views', f.views);
  if (opts.links) {
    const c = h('input', { type: 'checkbox', 'data-filter': 'links' });
    c.checked = filter.links;
    c.addEventListener('change', () => {
      filter.links = c.checked;
      onChange();
    });
    bar.append(h('label', { class: 'vdd-check' }, c, t('plain links too', 'auch einfache Links')));
  }
  return bar;
}

/** Jumps to an element: in this document or by opening its document. */
function go(ctx: Ctx, n: { urn: string | null; dir: string }, close?: () => void): void {
  close?.();
  const i = ctx.model().fragments.findIndex((f) => f.urn && f.urn === n.urn);
  if (i >= 0) ctx.jump(i);
  else ctx.openFragment(n.dir);
}

function stereotype(t: Ctx['t'], n: TraceNode): string {
  return `«${n.metaType ?? kindLabel(t, n.kind)}»`;
}

/** Confirms a suspect relation: sets rev= to the target's current revision (TRC-003). */
async function confirmRelation(ctx: Ctx, src: TraceNode, target: TraceNode, e: TraceEdge): Promise<boolean> {
  const { t } = ctx;
  if (!target.urn) return false;
  try {
    const plan = await rpc.call('vdd/planConfirmRelation', { dir: src.dir, file: e.file, line: e.line, urn: target.urn });
    ctx.flush();
    await rpc.execute(plan);
    toast(t('Relation confirmed (rev= updated).', 'Relation bestätigt (rev= aktualisiert).'));
    return true;
  } catch (err) {
    toast(String((err as Error).message ?? err), true);
    return false;
  }
}

// ------------------------------------------------- editing relations (TRC-008)

/** Runs a planning request and executes the plan; false on error. */
async function run(ctx: Ctx, method: string, params: unknown, done: string): Promise<boolean> {
  try {
    const plan = await rpc.call(method, params);
    ctx.flush();
    await rpc.execute(plan);
    toast(done);
    return true;
  } catch (err) {
    toast(String((err as Error).message ?? err), true);
    return false;
  }
}

let relTypes: Promise<string[]> | null = null;

/** Relation type from a short menu (DocDir and project types) or typed. */
function chooseRel(ctx: Ctx, anchor: Element, current?: string): Promise<string | null> {
  const { t } = ctx;
  relTypes ??= rpc.call<string[]>('vdd/relationTypes', {}).catch(() => ['see', 'refine', 'implement', 'verify', 'describe']);
  return new Promise((resolve) => {
    // Closing the menu without a choice leaves the promise pending: nothing happens.
    void relTypes!.then((types) => {
      const m = menu(anchor as HTMLElement, [
        ...types.filter((r) => r !== current).slice(0, 12).map((r) => ({ label: r, run: () => resolve(r) })),
        null,
        {
          label: t('Other…', 'Andere…'),
          run: () => void prompt(t('Relation type', 'Relationstyp'), t('Type (e.g. implement)', 'Typ (z. B. implement)'), '', 'OK', t('Cancel', 'Abbrechen')).then((v) => resolve(v?.trim() || null)),
        },
      ]);
      m.classList.add('vdd-rel-menu');
    });
  });
}

/** New relation from `a` to `b` after choosing its type. */
async function connect(ctx: Ctx, a: TraceNode, b: TraceNode, anchor: Element): Promise<boolean> {
  const { t } = ctx;
  if (!b.urn) return false;
  const rel = await chooseRel(ctx, anchor);
  if (!rel) return false;
  return run(ctx, 'vdd/planAddRelation', { dir: a.dir, urn: b.urn, rel }, t(`Relation ${a.name} —${rel}→ ${b.name} added.`, `Relation ${a.name} —${rel}→ ${b.name} hinzugefügt.`));
}

type RelationChange = { action: 'retarget'; urn: string } | { action: 'set-rel'; rel: string } | { action: 'remove' };

/** Changes or removes the relation `e` from `src` to `target`. */
function changeRelation(ctx: Ctx, src: TraceNode, target: TraceNode, e: TraceEdge, change: RelationChange): Promise<boolean> {
  const { t } = ctx;
  if (!target.urn) return Promise.resolve(false);
  const done =
    change.action === 'remove' ? t('Relation removed.', 'Relation entfernt.') : change.action === 'set-rel' ? t('Relation type changed.', 'Relationstyp geändert.') : t('Relation now points to the new target.', 'Relation zeigt jetzt auf das neue Ziel.');
  return run(ctx, 'vdd/planEditRelation', { dir: src.dir, file: e.file, line: e.line, urn: target.urn, change }, done);
}

/** Actions of a relation in the graph: jump, confirm, change type or target, remove. */
function edgeMenu(ctx: Ctx, g: TraceGraph, e: TraceEdge, anchor: Element, close: () => void, render: () => Promise<void>): void {
  const { t } = ctx;
  const src = g.nodes[e.from];
  const dst = g.nodes[e.to];
  const after = (ok: boolean) => {
    if (ok) void render();
  };
  const inText = e.kind === 'text';
  const editable = e.kind === 'relation' || inText;
  menu(anchor as HTMLElement, [
    { label: t('Go to source', 'Zur Quelle'), hint: src.name, run: () => go(ctx, src, close) },
    { label: t('Go to target', 'Zum Ziel'), hint: dst.name, run: () => go(ctx, dst, close) },
    e.suspect ? { label: t('Confirm (update rev=)', 'Bestätigen (rev= aktualisieren)'), run: () => void confirmRelation(ctx, src, dst, e).then(after) } : null,
    null,
    editable
      ? { label: t('Change relation type…', 'Relationstyp ändern…'), hint: e.rel, run: () => void chooseRel(ctx, anchor, e.rel).then(async (rel) => { if (rel) after(await changeRelation(ctx, src, dst, e, { action: 'set-rel', rel })); }) }
      : null,
    editable
      ? {
          label: t('Change target…', 'Ziel ändern…'),
          tip: t('or drag the arrow onto an element', 'oder Pfeil auf ein Element ziehen'),
          run: () =>
            void pickTarget(t).then(async (p) => { if (p?.target.urn) after(await changeRelation(ctx, src, dst, e, { action: 'retarget', urn: p.target.urn })); }),
        }
      : null,
    e.kind === 'relation'
      ? {
          label: t('Remove relation…', 'Relation entfernen…'),
          danger: true,
          run: () =>
            void confirm(t('Remove relation', 'Relation entfernen'), `${src.name} —${e.rel}→ ${dst.name}`, t('Remove', 'Entfernen'), t('Cancel', 'Abbrechen')).then(
              async (ok) => { if (ok) after(await changeRelation(ctx, src, dst, e, { action: 'remove' })); },
            ),
        }
      : inText
        ? { label: t('Remove: link in the text', 'Entfernen: Link im Text'), tip: t('edit it there', 'dort bearbeiten'), run: () => go(ctx, src, close) }
        : null,
  ]);
}

// ------------------------------------------------------------------ graph

const W = 210;
const H = 58;
const GAP_X = 90;
const GAP_Y = 22;
const SVG = 'http://www.w3.org/2000/svg';

function svg<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Record<string, string | number> = {}): SVGElementTagNameMap[K] {
  const e = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
  return e;
}

function clip(s: string, n: number): string {
  return s.length > n ? s.slice(0, n - 1) + '…' : s;
}

/** Layered layout: one column per distance (incoming left, outgoing right). */
export function layout(g: TraceGraph): { x: number; y: number }[] {
  const min = Math.min(0, ...g.levels);
  const cols = new Map<number, number[]>();
  g.levels.forEach((l, i) => cols.set(l, [...(cols.get(l) ?? []), i]));
  const tallest = Math.max(...[...cols.values()].map((c) => c.length));
  const pos: { x: number; y: number }[] = [];
  for (const [l, ids] of cols) {
    // Stable order: by document, then path, centered vertically.
    ids.sort((a, b) => `${g.nodes[a].document}/${g.nodes[a].aliasPath}`.localeCompare(`${g.nodes[b].document}/${g.nodes[b].aliasPath}`));
    const offset = ((tallest - ids.length) * (H + GAP_Y)) / 2;
    ids.forEach((id, k) => (pos[id] = { x: 20 + (l - min) * (W + GAP_X), y: 20 + offset + k * (H + GAP_Y) }));
  }
  return pos;
}

/** Editing by dragging (TRC-008): node onto node = new relation, edge onto node = new target. */
export interface GraphEdit {
  connect(from: number, to: number): void;
  retarget(e: TraceEdge, to: number): void;
}

/**
 * SVG of a relation graph; `onNode`/`onEdge` handle clicks. With `edit`,
 * dragging a node onto another one or an edge onto a node calls it.
 */
export function graphSvg(ctx: Ctx, g: TraceGraph, onNode: (i: number) => void, onEdge: (e: TraceEdge) => void, edit?: GraphEdit): SVGSVGElement {
  const { t } = ctx;
  const pos = layout(g);
  const width = Math.max(...pos.map((p) => p.x)) + W + 20;
  const height = Math.max(...pos.map((p) => p.y)) + H + 20;
  const root = svg('svg', { class: 'vdd-graph', width, height, viewBox: `0 0 ${width} ${height}` });
  // Dragging: a line from the grabbed node or edge to the pointer.
  let drag: { from: { x: number; y: number }; node?: number; edge?: TraceEdge; line?: SVGLineElement; moved: boolean; x0: number; y0: number } | null = null;
  let suppressClick = false;
  const point = (ev: MouseEvent) => {
    const r = root.getBoundingClientRect();
    return { x: ev.clientX - r.left, y: ev.clientY - r.top };
  };
  const startDrag = (ev: MouseEvent, from: { x: number; y: number }, what: { node?: number; edge?: TraceEdge }) => {
    if (!edit || ev.button !== 0) return;
    suppressClick = false;
    drag = { from, ...what, moved: false, x0: ev.clientX, y0: ev.clientY };
  };
  root.addEventListener('mousemove', (ev) => {
    if (!drag) return;
    if (!drag.moved && Math.hypot(ev.clientX - drag.x0, ev.clientY - drag.y0) < 6) return;
    drag.moved = true;
    root.classList.add('vdd-dragging');
    const p = point(ev);
    if (!drag.line) {
      drag.line = svg('line', { class: 'vdd-drag-line', x1: drag.from.x, y1: drag.from.y, 'marker-end': 'url(#vdd-arrow)' });
      root.append(drag.line);
    }
    drag.line.setAttribute('x2', String(p.x));
    drag.line.setAttribute('y2', String(p.y));
    root.querySelectorAll('.vdd-drop').forEach((n) => n.classList.remove('vdd-drop'));
    (ev.target as Element).closest?.('.vdd-node')?.classList.add('vdd-drop');
  });
  const endDrag = (ev: MouseEvent) => {
    const d = drag;
    drag = null;
    if (!d) return;
    d.line?.remove();
    root.classList.remove('vdd-dragging');
    root.querySelectorAll('.vdd-drop').forEach((n) => n.classList.remove('vdd-drop'));
    if (!d.moved || !edit) return;
    suppressClick = true;
    const target = (ev.target as Element).closest?.('.vdd-node') as SVGGElement | null;
    if (!target) return;
    const to = Number(target.dataset.index);
    if (d.node !== undefined && to !== d.node) edit.connect(d.node, to);
    else if (d.edge && to !== d.edge.to && to !== d.edge.from) edit.retarget(d.edge, to);
  };
  root.addEventListener('mouseup', endDrag);
  root.addEventListener('mouseleave', () => {
    drag?.line?.remove();
    root.classList.remove('vdd-dragging');
    drag = null;
  });
  const defs = svg('defs');
  for (const [id, cls] of [['vdd-arrow', 'vdd-arrowhead'], ['vdd-arrow-suspect', 'vdd-arrowhead vdd-suspect']]) {
    const m = svg('marker', { id, viewBox: '0 0 10 10', refX: 10, refY: 5, markerWidth: 8, markerHeight: 8, orient: 'auto-start-reverse' });
    m.append(svg('path', { d: 'M 0 0 L 10 5 L 0 10 z', class: cls }));
    defs.append(m);
  }
  root.append(defs);

  // Edges first (under the nodes). Parallel edges between the same pair are fanned out.
  const pairCount = new Map<string, number>();
  for (const e of g.edges) {
    const a = pos[e.from];
    const b = pos[e.to];
    const key = [e.from, e.to].sort().join('-');
    const k = pairCount.get(key) ?? 0;
    pairCount.set(key, k + 1);
    const fan = k * 14;
    const forward = b.x >= a.x;
    const x1 = forward ? a.x + W : a.x;
    const x2 = forward ? b.x : b.x + W;
    const y1 = a.y + H / 2 + fan;
    const y2 = b.y + H / 2 + fan;
    let d: string;
    if (a.x === b.x) {
      // Same column: loop out to the right.
      d = `M ${a.x + W} ${y1} C ${a.x + W + 60} ${y1}, ${b.x + W + 60} ${y2}, ${b.x + W} ${y2}`;
    } else {
      const dx = (x2 - x1) / 2;
      d = `M ${x1} ${y1} C ${x1 + dx} ${y1}, ${x2 - dx} ${y2}, ${x2} ${y2}`;
    }
    const group = svg('g', { class: e.suspect ? 'vdd-edge vdd-suspect' : 'vdd-edge', 'data-rel': e.rel, 'data-index': g.edges.indexOf(e) });
    const path = svg('path', { d, 'marker-end': `url(#${e.suspect ? 'vdd-arrow-suspect' : 'vdd-arrow'})` });
    const hit = svg('path', { d, class: 'vdd-edge-hit' });
    const label = svg('text', { x: (x1 + x2) / 2 + (a.x === b.x ? W / 2 + 40 : 0), y: (y1 + y2) / 2 - 4, 'text-anchor': 'middle' });
    label.textContent = (e.suspect ? '⚠ ' : '') + e.rel;
    const title = svg('title');
    title.textContent = e.suspect
      ? t(`${e.rel}: target changed since the relation was set – click to confirm`, `${e.rel}: Ziel hat sich seit dem Setzen geändert – Klick zum Bestätigen`)
      : `${g.nodes[e.from].name} —${e.rel}→ ${g.nodes[e.to].name}`;
    group.append(title, path, hit, label);
    group.addEventListener('click', () => {
      if (!suppressClick) onEdge(e);
    });
    group.addEventListener('mousedown', (ev) => startDrag(ev, { x: x1, y: y1 }, { edge: e }));
    root.append(group);
  }

  g.nodes.forEach((n, i) => {
    const p = pos[i];
    const group = svg('g', { class: i === 0 ? 'vdd-node vdd-node-start' : 'vdd-node', transform: `translate(${p.x},${p.y})`, 'data-index': i });
    group.append(svg('rect', { width: W, height: H, rx: 3 }));
    // UML: stereotype, name, compartment line, document.
    const st = svg('text', { x: W / 2, y: 14, 'text-anchor': 'middle', class: 'vdd-stereotype' });
    st.textContent = clip(stereotype(t, n), 34);
    const name = svg('text', { x: W / 2, y: 31, 'text-anchor': 'middle', class: 'vdd-node-name' });
    name.textContent = clip(n.shortName ? `${n.shortName} ${n.name}` : n.name, 30);
    const line = svg('line', { x1: 0, y1: 39, x2: W, y2: 39 });
    const doc = svg('text', { x: W / 2, y: 52, 'text-anchor': 'middle', class: 'vdd-node-doc' });
    doc.textContent = clip(n.aliasPath, 34);
    const title = svg('title');
    title.textContent = `${n.name}\n${n.aliasPath}`;
    group.append(title, st, name, line, doc);
    group.addEventListener('click', () => {
      if (!suppressClick) onNode(i);
    });
    group.addEventListener('mousedown', (ev) => startDrag(ev, { x: p.x + W, y: p.y + H / 2 }, { node: i }));
    root.append(group);
  });
  return root;
}

/** Relation graph of a fragment (TRC-001) with depth, direction and filters (REF-012). */
export function showGraph(ctx: Ctx, f: DocFragment, preset: Partial<TraceFilter> = {}): void {
  const { t } = ctx;
  const filter: TraceFilter = { ...emptyFilter(), ...preset };
  let depth = 2;
  let direction: Direction = 'both';
  modal((close) => {
    const card = h('div', { class: 'vdd-trace' });
    const area = h('div', { class: 'vdd-graph-area' });
    const info = h('div', { class: 'vdd-hint' });
    const render = async () => {
      area.textContent = t('Loading…', 'Lade…');
      try {
        const g = await rpc.call<TraceGraph>('vdd/traceGraph', { dir: f.dir, depth, direction, filter });
        area.textContent = '';
        const suspect = g.edges.filter((e) => e.suspect).length;
        info.textContent =
          t(`${g.nodes.length} elements, ${g.edges.length} relations`, `${g.nodes.length} Elemente, ${g.edges.length} Relationen`) +
          (suspect ? t(` · ${suspect} to check (⚠)`, ` · ${suspect} zu prüfen (⚠)`) : '') +
          (g.truncated ? t(' · more beyond the depth', ' · weitere jenseits der Tiefe') : '');
        if (g.nodes.length === 1) area.append(h('div', { class: 'vdd-hint' }, t('No relations (with this filter).', 'Keine Relationen (mit diesem Filter).')));
        const edit: GraphEdit = {
          connect: (a, b) => void connect(ctx, g.nodes[a], g.nodes[b], svgEl.querySelector(`.vdd-node[data-index="${b}"]`) ?? area).then((ok) => { if (ok) void render(); }),
          retarget: (e, to) => void changeRelation(ctx, g.nodes[e.from], g.nodes[e.to], e, { action: 'retarget', urn: g.nodes[to].urn ?? '' }).then((ok) => { if (ok) void render(); }),
        };
        const svgEl = graphSvg(
          ctx,
          g,
          (i) => go(ctx, g.nodes[i], close),
          (e) => edgeMenu(ctx, g, e, svgEl.querySelector(`.vdd-edge[data-index="${g.edges.indexOf(e)}"]`) ?? svgEl, close, render),
          edit,
        );
        area.append(svgEl);
      } catch (err) {
        area.textContent = String((err as Error).message ?? err);
      }
    };
    const depthSel = h('select', { 'data-control': 'depth' });
    for (const d of [1, 2, 3, 4, 5, 6]) depthSel.append(h('option', { value: String(d) }, String(d)));
    depthSel.value = String(depth);
    depthSel.addEventListener('change', () => {
      depth = Number(depthSel.value);
      void render();
    });
    const dirSel = h('select', { 'data-control': 'direction' });
    for (const [v, l] of [
      ['both', t('both directions', 'beide Richtungen')],
      ['in', t('incoming', 'eingehend')],
      ['out', t('outgoing', 'ausgehend')],
    ]) dirSel.append(h('option', { value: v }, l));
    dirSel.value = direction;
    dirSel.addEventListener('change', () => {
      direction = dirSel.value as Direction;
      void render();
    });
    const head = h('div', { class: 'vdd-trace-head' }, h('label', {}, t('Depth', 'Tiefe'), depthSel), h('label', {}, t('Direction', 'Richtung'), dirSel));
    void filterBar(ctx, filter, () => void render(), { links: true }).then((bar) => head.append(bar));
    const closeBtn = h('button', {}, t('Close', 'Schließen'));
    closeBtn.addEventListener('click', close);
    const params = () => ({ dir: f.dir, depth, direction, filter });
    // TRC-008: a relation to an element that is not in the graph yet.
    const addBtn = h('button', { 'data-action': 'add-relation', title: t('New relation of this element to any element', 'Neue Relation dieses Elements zu einem beliebigen Element') }, t('Add relation…', 'Relation hinzufügen…'));
    addBtn.addEventListener('click', async () => {
      const p = await pickTarget(t);
      if (!p || !p.target.urn) return;
      const rel = p.rel ?? (await chooseRel(ctx, addBtn));
      if (rel && (await run(ctx, 'vdd/planAddRelation', { dir: f.dir, urn: p.target.urn, rel }, t('Relation added.', 'Relation hinzugefügt.')))) await render();
    });
    // TRC-009: the graph as PlantUML object diagram in the document or the clipboard.
    const insertBtn = h('button', { 'data-action': 'insert-diagram', title: t('Inserts the graph as PlantUML fragment (object.plantuml) after this element', 'Fügt den Graphen als PlantUML-Fragment (object.plantuml) nach diesem Element ein') }, t('Insert into document…', 'Ins Dokument übernehmen…'));
    insertBtn.addEventListener('click', async () => {
      const caption = await prompt(t('Insert graph as diagram', 'Graph als Diagramm übernehmen'), t('Caption (empty = no figure)', 'Bildunterschrift (leer = ohne Abbildung)'), t(`Relations of ${f.name}`, `Relationen von ${f.name}`), 'OK', t('Cancel', 'Abbrechen'));
      if (caption === null) return;
      const placement = f.depth === 0 ? 'first-child' : 'after';
      if (await run(ctx, 'vdd/planGraphDiagram', { graph: params(), anchor: f.dir, placement, caption: caption.trim() }, t('Diagram inserted (snapshot of the graph).', 'Diagramm eingefügt (Momentaufnahme des Graphen).'))) close();
    });
    const copyBtn = h('button', { 'data-action': 'copy-plantuml' }, t('Copy PlantUML', 'PlantUML kopieren'));
    copyBtn.addEventListener('click', async () => {
      try {
        const src = await rpc.call<string>('vdd/tracePlantuml', params());
        await navigator.clipboard.writeText(src);
        toast(t('PlantUML copied.', 'PlantUML kopiert.'));
      } catch (err) {
        toast(String((err as Error).message ?? err), true);
      }
    });
    card.append(
      h('h2', {}, t(`Relations of ${f.name}`, `Relationen von ${f.name}`)),
      head,
      info,
      area,
      h('p', { class: 'vdd-hint' }, t('Drag an element onto another one to add a relation, an arrow onto an element to change its target; click an arrow for more.', 'Element auf ein anderes ziehen: neue Relation; Pfeil auf ein Element ziehen: neues Ziel; Klick auf einen Pfeil: weitere Aktionen.')),
      h('div', { class: 'vdd-buttons' }, addBtn, insertBtn, copyBtn, closeBtn),
    );
    void render();
    return card;
  });
}

// ----------------------------------------------------------------- matrix

interface TraceMatrix {
  rows: TraceNode[];
  cols: TraceNode[];
  cells: { row: number; col: number; rels: string[]; suspect: boolean }[];
  uncoveredRows: number[];
  uncoveredCols: number[];
}

/** Scope selection: a document of the workspace and an element filter. */
async function scopeControls(ctx: Ctx, label: string, scope: { document: string; filter: TraceFilter }, onChange: () => void): Promise<HTMLElement> {
  const { t } = ctx;
  const f = await facets();
  const box = h('fieldset', { class: 'vdd-scope' }, h('legend', {}, label));
  const doc = h('select', { 'data-scope': 'document' });
  doc.append(h('option', { value: '' }, t('all documents', 'alle Dokumente')));
  for (const d of f.documents) doc.append(h('option', { value: d }, d));
  doc.value = scope.document;
  doc.addEventListener('change', () => {
    scope.document = doc.value;
    scope.filter.documents = doc.value ? [doc.value] : [];
    onChange();
  });
  const type = h('select', { 'data-scope': 'type' });
  type.append(h('option', { value: '' }, t('all types', 'alle Typen')));
  for (const v of f.types) type.append(h('option', { value: v }, v));
  type.value = scope.filter.types[0] ?? '';
  type.addEventListener('change', () => {
    scope.filter.types = type.value ? [type.value] : [];
    onChange();
  });
  box.append(h('label', {}, t('Document', 'Dokument'), doc), h('label', {}, t('Type', 'Typ'), type));
  return box;
}

/** Trace matrix (TRC-002): source and target ranges, uncovered elements highlighted. */
export function showMatrix(ctx: Ctx): void {
  const { t } = ctx;
  const own = ctx.model().alias;
  const rows = { document: own, filter: { ...emptyFilter(), documents: [own] } };
  const cols = { document: '', filter: emptyFilter() };
  const relFilter = emptyFilter();
  modal((close) => {
    const card = h('div', { class: 'vdd-trace' });
    const area = h('div', { class: 'vdd-matrix-area' });
    const info = h('div', { class: 'vdd-hint' });
    const render = async () => {
      area.textContent = t('Loading…', 'Lade…');
      try {
        const m = await rpc.call<TraceMatrix>('vdd/traceMatrix', { rows: { filter: rows.filter }, cols: { filter: cols.filter }, filter: relFilter, both: true });
        area.textContent = '';
        info.textContent = t(
          `${m.rows.length} × ${m.cols.length}; not covered: ${m.uncoveredRows.length} rows, ${m.uncoveredCols.length} columns`,
          `${m.rows.length} × ${m.cols.length}; nicht abgedeckt: ${m.uncoveredRows.length} Zeilen, ${m.uncoveredCols.length} Spalten`,
        );
        if (!m.rows.length || !m.cols.length) {
          area.append(h('div', { class: 'vdd-hint' }, t('No elements in one of the ranges.', 'Einer der Bereiche enthält keine Elemente.')));
          return;
        }
        const table = h('table', { class: 'vdd-matrix' });
        const head = h('tr', {}, h('th', {}, ''));
        m.cols.forEach((c, i) => {
          const th = h('th', { class: m.uncoveredCols.includes(i) ? 'vdd-uncovered' : '', title: `${c.name}\n${c.aliasPath}` }, h('span', {}, clip(c.shortName ?? c.name, 28)));
          th.addEventListener('click', () => go(ctx, c, close));
          head.append(th);
        });
        table.append(head);
        const cellAt = new Map(m.cells.map((c) => [`${c.row}:${c.col}`, c]));
        m.rows.forEach((r, ri) => {
          const th = h('th', { class: m.uncoveredRows.includes(ri) ? 'vdd-uncovered' : '', title: `${r.name}\n${r.aliasPath}` }, clip(r.shortName ? `${r.shortName} ${r.name}` : r.name, 40));
          th.addEventListener('click', () => go(ctx, r, close));
          const tr = h('tr', {}, th);
          m.cols.forEach((c, ci) => {
            const cell = cellAt.get(`${ri}:${ci}`);
            const td = h('td', { class: cell ? (cell.suspect ? 'vdd-hit vdd-suspect' : 'vdd-hit') : '' }, cell ? (cell.suspect ? '⚠' : '✓') : '');
            if (cell) {
              td.title = `${r.name} ↔ ${c.name}: ${cell.rels.join(', ')}`;
              td.addEventListener('click', () => go(ctx, r, close));
            }
            tr.append(td);
          });
          table.append(tr);
        });
        area.append(table);
      } catch (err) {
        area.textContent = String((err as Error).message ?? err);
      }
    };
    const controls = h('div', { class: 'vdd-trace-head' });
    void Promise.all([
      scopeControls(ctx, t('Rows (sources)', 'Zeilen (Quellen)'), rows, () => void render()),
      scopeControls(ctx, t('Columns (targets)', 'Spalten (Ziele)'), cols, () => void render()),
      filterBar(ctx, relFilter, () => void render(), { links: true }).then((bar) => {
        // Only relation type and links here; element filters belong to the ranges.
        bar.querySelectorAll('select:not([data-filter="rels"])').forEach((s) => s.closest('label')?.remove());
        return bar;
      }),
    ]).then((parts) => controls.append(...parts));
    const closeBtn = h('button', {}, t('Close', 'Schließen'));
    closeBtn.addEventListener('click', close);
    card.append(h('h2', {}, t('Trace matrix', 'Trace-Matrix')), controls, info, area, h('div', { class: 'vdd-buttons' }, closeBtn));
    void render();
    return card;
  });
}

// ---------------------------------------------------------- impact, coverage

interface ImpactEntry {
  node: TraceNode;
  depth: number;
  rel: string;
  via: TraceNode;
  suspect: boolean;
}

function nodeRow(ctx: Ctx, n: TraceNode, hint: string, close: () => void): HTMLElement {
  const b = h('button', { class: 'vdd-result', title: n.aliasPath }, n.shortName ? `${n.shortName} ${n.name}` : n.name, h('span', { class: 'vdd-hint' }, hint));
  b.addEventListener('click', () => go(ctx, n, close));
  return b;
}

/** Elements transitively affected by a change of `f` (TRC-004). */
export function showImpact(ctx: Ctx, f: DocFragment): void {
  const { t } = ctx;
  const filter = emptyFilter();
  modal((close) => {
    const card = h('div', { class: 'vdd-trace' });
    const list = h('div', { class: 'vdd-results' });
    const render = async () => {
      list.textContent = t('Loading…', 'Lade…');
      const entries = await rpc.call<ImpactEntry[]>('vdd/traceImpact', { dir: f.dir, filter }).catch((e) => {
        list.textContent = String(e.message ?? e);
        return null;
      });
      if (!entries) return;
      list.textContent = '';
      if (!entries.length) list.append(h('div', { class: 'vdd-hint' }, t('No element depends on it via relations.', 'Kein Element hängt über Relationen davon ab.')));
      let depth = 0;
      for (const e of entries) {
        if (e.depth !== depth) {
          depth = e.depth;
          list.append(h('h3', {}, depth === 1 ? t('Directly', 'Direkt') : t(`Via ${depth - 1} more steps`, `Über ${depth - 1} weitere Schritte`)));
        }
        const via = e.via.urn === f.urn ? '' : t(` → ${e.via.name}`, ` → ${e.via.name}`);
        list.append(nodeRow(ctx, e.node, `${e.suspect ? '⚠ ' : ''}${e.rel}${via} · ${e.node.aliasPath}`, close));
      }
    };
    const closeBtn = h('button', {}, t('Close', 'Schließen'));
    closeBtn.addEventListener('click', close);
    const head = h('div', { class: 'vdd-trace-head' });
    void filterBar(ctx, filter, () => void render(), { links: true }).then((bar) => head.append(bar));
    card.append(
      h('h2', {}, t(`Affected by changes of ${f.name}`, `Betroffen von Änderungen an ${f.name}`)),
      h('p', { class: 'vdd-hint' }, t('Elements whose relations point to this element or an enclosing section, transitively.', 'Elemente, deren Relationen auf dieses Element oder einen umgebenden Abschnitt zeigen, transitiv.')),
      head,
      list,
      h('div', { class: 'vdd-buttons' }, closeBtn),
    );
    void render();
    return card;
  });
}

/** Elements of a type without relations of a type (TRC-005). */
export function showCoverage(ctx: Ctx): void {
  const { t } = ctx;
  const own = ctx.model().alias;
  const scope = { document: own, filter: { ...emptyFilter(), documents: [own] } };
  let rel = '';
  let direction: Direction = 'both';
  modal((close) => {
    const card = h('div', { class: 'vdd-trace' });
    const list = h('div', { class: 'vdd-results' });
    const info = h('div', { class: 'vdd-hint' });
    const render = async () => {
      list.textContent = t('Loading…', 'Lade…');
      const nodes = await rpc
        .call<TraceNode[]>('vdd/traceCoverage', { scope: { filter: scope.filter }, rels: rel ? [rel] : [], direction })
        .catch((e) => {
          list.textContent = String(e.message ?? e);
          return null;
        });
      if (!nodes) return;
      list.textContent = '';
      info.textContent = rel
        ? t(`${nodes.length} elements without relation "${rel}"`, `${nodes.length} Elemente ohne Relation „${rel}“`)
        : t(`${nodes.length} elements without any relation`, `${nodes.length} Elemente ganz ohne Relation`);
      for (const n of nodes) list.append(nodeRow(ctx, n, `${n.metaType ?? kindLabel(t, n.kind)} · ${n.aliasPath}`, close));
    };
    const controls = h('div', { class: 'vdd-trace-head' });
    void facets().then(async (f) => {
      controls.append(await scopeControls(ctx, t('Elements', 'Elemente'), scope, () => void render()));
      const relSel = h('select', { 'data-control': 'rel' });
      relSel.append(h('option', { value: '' }, t('any relation (orphans)', 'irgendeine Relation (verwaiste)')));
      for (const r of f.rels) relSel.append(h('option', { value: r }, r));
      relSel.addEventListener('change', () => {
        rel = relSel.value;
        void render();
      });
      const dirSel = h('select', { 'data-control': 'direction' });
      for (const [v, l] of [
        ['both', t('in either direction', 'in beliebiger Richtung')],
        ['in', t('incoming (e.g. verified by)', 'eingehend (z. B. verifiziert durch)')],
        ['out', t('outgoing', 'ausgehend')],
      ]) dirSel.append(h('option', { value: v }, l));
      dirSel.addEventListener('change', () => {
        direction = dirSel.value as Direction;
        void render();
      });
      controls.append(h('label', {}, t('without relation', 'ohne Relation'), relSel), h('label', {}, t('Direction', 'Richtung'), dirSel));
    });
    const closeBtn = h('button', {}, t('Close', 'Schließen'));
    closeBtn.addEventListener('click', close);
    card.append(h('h2', {}, t('Coverage', 'Abdeckung')), controls, info, list, h('div', { class: 'vdd-buttons' }, closeBtn));
    void render();
    return card;
  });
}

// ------------------------------------------------------------ backlinks

type Incoming = DocFragment['incomingLinks'][number];

/** Backlinks of an element with filters by relation, type, kind and document (REF-006, REF-012). */
export function showBacklinks(ctx: Ctx, f: DocFragment, open: (l: Incoming) => void): void {
  const { t } = ctx;
  const filter = emptyFilter();
  modal((close) => {
    const list = h('div', { class: 'vdd-results' });
    const info = h('div', { class: 'vdd-hint' });
    const render = () => {
      const relOf = (l: Incoming) => l.rel ?? (l.kind === 'reference' ? 'include' : l.kind === 'text' ? 'link' : l.kind);
      const shown = f.incomingLinks.filter(
        (l) =>
          (!filter.rels.length || filter.rels.includes(relOf(l))) &&
          (!filter.types.length || (l.fromType !== null && filter.types.includes(l.fromType))) &&
          (!filter.kinds.length || filter.kinds.includes(l.fromKind)) &&
          (!filter.documents.length || (l.fromDocument !== null && filter.documents.includes(l.fromDocument))) &&
          (!filter.views.length || !l.fromViews?.length || l.fromViews.some((v) => filter.views.includes(v))),
      );
      info.textContent = t(`${shown.length} of ${f.incomingLinks.length}`, `${shown.length} von ${f.incomingLinks.length}`);
      list.textContent = '';
      for (const l of shown) {
        const b = h('button', { class: 'vdd-result', title: l.fromAliasPath }, l.fromName, h('span', { class: 'vdd-hint' }, `${relOf(l)} · ${l.fromAliasPath}`));
        b.addEventListener('click', () => {
          close();
          open(l);
        });
        list.append(b);
      }
    };
    const head = h('div', { class: 'vdd-trace-head' });
    void filterBar(ctx, filter, render).then((bar) => head.append(bar));
    const closeBtn = h('button', {}, t('Close', 'Schließen'));
    closeBtn.addEventListener('click', close);
    render();
    return h('div', { class: 'vdd-trace' }, h('h2', {}, t(`Who references ${f.name}?`, `Wer verweist auf ${f.name}?`)), head, info, list, h('div', { class: 'vdd-buttons' }, closeBtn));
  });
}

// ------------------------------------------------------- at the element

/** Compact relation counts per type at the element (TRC-007); a click opens the filtered graph. */
export function relationChips(ctx: Ctx, f: DocFragment): HTMLElement | null {
  const { t } = ctx;
  if (!f.relationCounts?.length) return null;
  const box = h('span', { class: 'vdd-rel-chips' });
  for (const c of f.relationCounts) {
    const parts = [c.incoming ? `←${c.incoming}` : '', c.outgoing ? `→${c.outgoing}` : ''].filter(Boolean).join(' ');
    const b = h('button', { class: 'vdd-rel-chip', 'data-rel': c.rel }, `${c.rel} ${parts}`);
    b.title = t(`${c.rel}: ${c.incoming} incoming, ${c.outgoing} outgoing – show graph`, `${c.rel}: ${c.incoming} eingehend, ${c.outgoing} ausgehend – Graph zeigen`);
    b.addEventListener('click', (e) => {
      e.stopPropagation();
      showGraph(ctx, f, { rels: [c.rel] });
    });
    box.append(b);
  }
  return box;
}

// ------------------------------------------------------- diff (TRC-010)

interface DiffEdge {
  from: TraceNode;
  to: TraceNode;
  rel: string;
  file: string;
  line: number;
  targetChanged: boolean;
  suspect: boolean;
  gone: boolean;
}

interface TraceDiff {
  base: string;
  added: DiffEdge[];
  removed: DiffEdge[];
  check: DiffEdge[];
  newRoots: string[];
}

/** Last compared state; empty: the server picks the default branch. */
let lastRev = '';

/** Relations compared with a Git state, e.g. the target branch of a pull request (TRC-010). */
export function showDiff(ctx: Ctx): void {
  const { t } = ctx;
  const filter = emptyFilter();
  modal((close) => {
    const card = h('div', { class: 'vdd-trace vdd-trace-diff' });
    const list = h('div', { class: 'vdd-results' });
    const info = h('div', { class: 'vdd-hint' });
    const rev = h('input', { type: 'text', list: 'vdd-revs', 'data-control': 'rev', value: lastRev, placeholder: 'main, origin/main, v1.0, HEAD~3 …' });
    const revs = h('datalist', { id: 'vdd-revs' }, ...['main', 'origin/main', 'HEAD', 'HEAD~1'].map((r) => h('option', { value: r })));
    const row = (e: DiffEdge, sign: string, hint: string) => {
      const label = (n: TraceNode) => (n.shortName ? `${n.shortName} ${n.name}` : n.name);
      const b = h('button', { class: `vdd-result vdd-diff-${sign === '+' ? 'added' : sign === '−' ? 'removed' : 'check'}`, title: `${e.from.aliasPath} → ${e.to.aliasPath}` }, `${sign} ${label(e.from)} —${e.rel}→ ${label(e.to)}`, h('span', { class: 'vdd-hint' }, hint));
      if (e.gone && !e.from.dir) b.disabled = true;
      else b.addEventListener('click', () => go(ctx, e.from, close));
      return b;
    };
    const render = async () => {
      const r = rev.value.trim();
      lastRev = r;
      list.textContent = t('Comparing…', 'Vergleiche…');
      info.textContent = '';
      const d = await rpc.call<TraceDiff>('vdd/traceDiff', { rev: r, filter }).catch((err) => {
        list.textContent = String(err.message ?? err);
        return null;
      });
      if (!d) return;
      if (!rev.value.trim()) rev.value = d.base;
      list.textContent = '';
      info.textContent = t(
        `Compared with ${d.base}: ${d.added.length} new, ${d.removed.length} removed, ${d.check.length} to check`,
        `Verglichen mit ${d.base}: ${d.added.length} neu, ${d.removed.length} entfernt, ${d.check.length} zu prüfen`,
      );
      const section = (title: string, items: HTMLElement[]) => {
        if (items.length) list.append(h('h3', {}, `${title} (${items.length})`), ...items);
      };
      section(t('To check', 'Zu prüfen'), d.check.map((e) => row(e, '?', [e.targetChanged ? t('target changed', 'Ziel geändert') : '', e.suspect ? t('rev= outdated', 'rev= veraltet') : ''].filter(Boolean).join(' · '))));
      section(t('New', 'Neu'), d.added.map((e) => row(e, '+', e.from.aliasPath)));
      section(t('Removed', 'Entfernt'), d.removed.map((e) => row(e, '−', e.gone ? t('element removed', 'Element entfernt') : e.from.aliasPath)));
      if (d.newRoots.length) list.append(h('p', { class: 'vdd-hint' }, t(`New in this state (all relations new): ${d.newRoots.join(', ')}`, `Neu in diesem Stand (alle Relationen neu): ${d.newRoots.join(', ')}`)));
      if (!d.added.length && !d.removed.length && !d.check.length) list.append(h('div', { class: 'vdd-hint' }, t('No differences in the relations.', 'Keine Unterschiede bei den Relationen.')));
    };
    rev.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') void render();
    });
    const go_ = h('button', { class: 'vdd-primary', 'data-action': 'compare' }, t('Compare', 'Vergleichen'));
    go_.addEventListener('click', () => void render());
    const head = h('div', { class: 'vdd-trace-head' }, h('label', {}, t('Compare with Git state', 'Vergleichen mit Git-Stand'), rev, revs), go_);
    void filterBar(ctx, filter, () => void render(), { links: true }).then((bar) => head.append(bar));
    const closeBtn = h('button', {}, t('Close', 'Schließen'));
    closeBtn.addEventListener('click', close);
    card.append(
      h('h2', {}, t('Traceability diff', 'Traceability-Diff')),
      h('p', { class: 'vdd-hint' }, t('Relations of the working tree (including unsaved changes) compared with a branch, tag or commit – "to check": the target changed since then or rev= is outdated.', 'Relationen des Arbeitsstands (inkl. ungespeicherter Änderungen) gegenüber einem Branch, Tag oder Commit – „zu prüfen“: das Ziel hat sich seitdem geändert oder rev= ist veraltet.')),
      head,
      info,
      list,
      h('div', { class: 'vdd-buttons' }, closeBtn),
    );
    void render();
    return card;
  });
}

/** Entries of the trace menu (toolbar and element menu). */
export function traceItems(ctx: Ctx, f: DocFragment | null) {
  const { t } = ctx;
  return [
    f ? { label: t('Relation graph…', 'Relationsgraph…'), hint: f.name, run: () => showGraph(ctx, f) } : null,
    f ? { label: t('Impact analysis…', 'Auswirkungsanalyse…'), tip: t('who depends on it', 'wer hängt davon ab'), run: () => showImpact(ctx, f) } : null,
    { label: t('Trace matrix…', 'Trace-Matrix…'), run: () => showMatrix(ctx) },
    { label: t('Coverage…', 'Abdeckung…'), tip: t('e.g. requirements without test', 'z. B. Anforderungen ohne Test'), run: () => showCoverage(ctx) },
    { label: t('Traceability diff…', 'Traceability-Diff…'), tip: t('compared with a Git state', 'gegenüber einem Git-Stand'), run: () => showDiff(ctx) },
  ];
}

/** Toolbar menu "Traceability". */
export function traceMenu(ctx: Ctx, anchor: HTMLElement, f: DocFragment | null): void {
  menu(anchor, traceItems(ctx, f));
}
