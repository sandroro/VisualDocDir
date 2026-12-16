//! Traceability over relations (TRC-001 … TRC-005, TRC-007, REF-012):
//! relation graph with depth and filters, trace matrix with uncovered
//! elements, impact analysis, coverage overview, relation counts and
//! suspect relations (pinned `rev=` differs from the target's current
//! revision, TRC-003).
//!
//! Edges are the relations of `relations.list`/`relations.json` and links in
//! the text that carry `rel=`; on request also plain links (`link`) and
//! references (`include`). Implicit links (shortName) are no edges.
//!
//! Also: editing relations from the graph (TRC-008) and the graph as
//! PlantUML object diagram (TRC-009).
//!
//! dd:urn:uuid:354e8a14-62be-4731-b1bd-9594f37bb3e5?rel=implement
//! dd:urn:uuid:6ee1dd90-e077-450e-9151-cb8305af4030?rel=implement
//! dd:urn:uuid:493cd5c5-ea6c-4e73-b326-d2cba92723c2?rel=implement

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::model::FragmentId;
use crate::naming::{self, element_kind};
use crate::revisions::Revisions;
use crate::uri::RecordType;
use crate::workspace::{LinkKind, LinkRef, Workspace};

/// Relation type of plain text links without `rel=`.
pub const PLAIN_LINK: &str = "link";
/// Relation type of `reference.txt` (included content).
pub const INCLUDE: &str = "include";

/// Filters of graph, matrix, lists and searches (REF-012). Empty lists match all.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TraceFilter {
    /// Relation types (`implement`, `verify`, …; `link`, `include`).
    pub rels: Vec<String>,
    /// Element kinds as serialized (`section`, `text`, `table`, …).
    pub kinds: Vec<String>,
    /// Meta data types (`type` in meta.yaml, e.g. `requirement`).
    pub types: Vec<String>,
    /// Documents (aliases of articles).
    pub documents: Vec<String>,
    /// Views (`view` in meta.yaml); fragments without views belong to all.
    pub views: Vec<String>,
    /// Count plain links and references as edges too.
    pub links: bool,
}

/// An element in traceability results.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceNode {
    #[serde(skip)]
    pub id: FragmentId,
    pub urn: Option<String>,
    /// Name as shown in the editor.
    pub name: String,
    pub alias_path: String,
    /// Alias of the document (article).
    pub document: Option<String>,
    pub kind: String,
    /// `type` of the meta data.
    pub meta_type: Option<String>,
    pub short_name: Option<String>,
    pub dir: PathBuf,
}

/// A relation between two elements.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceEdge {
    /// Index of the source in `nodes`.
    pub from: usize,
    pub to: usize,
    pub rel: String,
    /// `relation`, `text` or `reference`.
    pub kind: LinkKind,
    /// File and line of the link (for jumping and editing).
    pub file: String,
    pub line: u32,
    /// Pinned revision differs from the current one (TRC-003).
    pub suspect: bool,
    pub pinned_rev: Option<String>,
    pub current_rev: Option<String>,
}

/// Relation graph around one element (TRC-001).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceGraph {
    pub nodes: Vec<TraceNode>,
    /// Distance from the start per node: negative = reached via incoming edges.
    pub levels: Vec<i32>,
    pub edges: Vec<TraceEdge>,
    /// More relations beyond the depth limit.
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    In,
    Out,
    #[default]
    Both,
}

/// One edge before it is placed into a result.
#[derive(Debug, Clone)]
struct RawEdge {
    from: FragmentId,
    to: FragmentId,
    rel: String,
    link: LinkRef,
}

/// Relation type of a link occurrence, or None if it is no edge under `links`.
fn rel_of(ws: &Workspace, r: LinkRef, links: bool) -> Option<String> {
    let l = ws.link(r);
    match r.kind {
        LinkKind::Relation => Some(l.uri.rel().unwrap_or("relation").to_string()),
        LinkKind::Text => match l.uri.rel() {
            Some(rel) => Some(rel.to_string()),
            None if links => Some(PLAIN_LINK.to_string()),
            None => None,
        },
        LinkKind::Reference if links => Some(INCLUDE.to_string()),
        _ => None,
    }
}

/// Serialized name of an element kind (`section`, `table-row`, …).
pub fn kind_name(ws: &Workspace, id: FragmentId) -> String {
    serde_json::to_value(element_kind(ws.get(id))).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

/// Index of all edges (outgoing per source, incoming per target).
pub struct TraceIndex<'a> {
    ws: &'a Workspace,
    revs: Option<&'a Revisions>,
    out: HashMap<FragmentId, Vec<RawEdge>>,
    inc: HashMap<FragmentId, Vec<RawEdge>>,
}

impl<'a> TraceIndex<'a> {
    /// All edges of the workspace under `filter.links` (relation types are filtered later).
    pub fn new(ws: &'a Workspace, revs: Option<&'a Revisions>, links: bool) -> TraceIndex<'a> {
        let mut out: HashMap<FragmentId, Vec<RawEdge>> = HashMap::new();
        let mut inc: HashMap<FragmentId, Vec<RawEdge>> = HashMap::new();
        for f in &ws.fragments {
            for r in ws.outgoing(f.id) {
                let Some(rel) = rel_of(ws, r, links) else { continue };
                let Some(to) = ws.resolve(&ws.link(r).uri) else { continue };
                let e = RawEdge { from: f.id, to, rel, link: r };
                inc.entry(to).or_default().push(e.clone());
                out.entry(f.id).or_default().push(e);
            }
        }
        TraceIndex { ws, revs, out, inc }
    }

    fn outgoing(&self, id: FragmentId) -> &[RawEdge] {
        self.out.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    fn incoming(&self, id: FragmentId) -> &[RawEdge] {
        self.inc.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// All edges: source, target, relation type, link occurrence.
    pub fn all_edges(&self) -> impl Iterator<Item = (FragmentId, FragmentId, &str, LinkRef)> + '_ {
        self.out.values().flatten().map(|e| (e.from, e.to, e.rel.as_str(), e.link))
    }

    /// Whether the pinned `rev=` of a link differs from its target's current revision.
    pub fn edge_suspect(&self, r: LinkRef) -> bool {
        let l = self.ws.link(r);
        let current = self.revs.and_then(|x| x.get(&l.uri.urn, &l.uri.record));
        matches!((l.uri.rev(), current), (Some(p), Some(c)) if p != c)
    }

    pub fn node(&self, id: FragmentId) -> TraceNode {
        let ws = self.ws;
        let f = ws.get(id);
        TraceNode {
            id,
            urn: f.urn.clone(),
            name: naming::display_name(f),
            alias_path: ws.alias_path(id),
            document: ws.article_of(id).map(|a| ws.get(a).alias.clone()),
            kind: kind_name(ws, id),
            meta_type: f.meta_str("type").map(str::to_string),
            short_name: f.meta_str("shortName").map(str::to_string),
            dir: f.dir.clone(),
        }
    }

    /// Whether an element passes the element filters (kind, type, document, view).
    pub fn matches(&self, id: FragmentId, filter: &TraceFilter) -> bool {
        let ws = self.ws;
        let f = ws.get(id);
        (filter.kinds.is_empty() || filter.kinds.contains(&kind_name(ws, id)))
            && (filter.types.is_empty() || f.meta_str("type").is_some_and(|t| filter.types.iter().any(|x| x == t)))
            && (filter.documents.is_empty()
                || ws.article_of(id).is_some_and(|a| filter.documents.contains(&ws.get(a).alias)))
            && (filter.views.is_empty() || {
                let v = f.meta_list("view");
                v.is_empty() || v.iter().any(|x| filter.views.contains(x))
            })
    }

    fn rel_ok(filter: &TraceFilter, rel: &str) -> bool {
        filter.rels.is_empty() || filter.rels.iter().any(|r| r == rel)
    }

    fn edge(&self, e: &RawEdge, from: usize, to: usize) -> TraceEdge {
        let l = self.ws.link(e.link);
        let pinned = l.uri.rev().map(str::to_string);
        let current = self.revs.and_then(|r| r.get(&l.uri.urn, &l.uri.record)).map(str::to_string);
        TraceEdge {
            from,
            to,
            rel: e.rel.clone(),
            kind: e.link.kind,
            file: l.file.clone(),
            line: l.start.line,
            suspect: matches!((&pinned, &current), (Some(p), Some(c)) if p != c),
            pinned_rev: pinned,
            current_rev: current,
        }
    }

    /// Relation graph around `start` up to `depth` steps (TRC-001).
    pub fn graph(&self, start: FragmentId, depth: usize, dir: Direction, filter: &TraceFilter) -> TraceGraph {
        let mut index: HashMap<FragmentId, usize> = HashMap::new();
        let mut nodes = vec![self.node(start)];
        let mut levels = vec![0];
        index.insert(start, 0);
        let mut edges: Vec<TraceEdge> = Vec::new();
        let mut seen_edges: HashSet<(FragmentId, FragmentId, String, usize)> = HashSet::new();
        let mut truncated = false;
        let mut queue = VecDeque::from([(start, 0usize)]);
        while let Some((id, dist)) = queue.pop_front() {
            let level = levels[index[&id]];
            let mut step = |e: &RawEdge, other: FragmentId, outward: bool| {
                if !Self::rel_ok(filter, &e.rel) || (other != start && !self.matches(other, filter)) {
                    return;
                }
                if let std::collections::hash_map::Entry::Vacant(slot) = index.entry(other) {
                    if dist >= depth {
                        truncated = true;
                        return;
                    }
                    slot.insert(nodes.len());
                    nodes.push(self.node(other));
                    levels.push(if outward { level.max(0) + 1 } else { level.min(0) - 1 });
                    queue.push_back((other, dist + 1));
                }
                if seen_edges.insert((e.from, e.to, e.rel.clone(), e.link.index)) {
                    edges.push(self.edge(e, index[&e.from], index[&e.to]));
                }
            };
            if dir != Direction::In {
                for e in self.outgoing(id) {
                    step(e, e.to, true);
                }
            }
            if dir != Direction::Out {
                for e in self.incoming(id) {
                    step(e, e.from, false);
                }
            }
        }
        // Edges between nodes found later (e.g. a relation between two neighbours).
        let ids: Vec<FragmentId> = nodes.iter().map(|n| n.id).collect();
        for &id in &ids {
            for e in self.outgoing(id) {
                if let (Some(&a), Some(&b)) = (index.get(&e.from), index.get(&e.to)) {
                    if Self::rel_ok(filter, &e.rel) && seen_edges.insert((e.from, e.to, e.rel.clone(), e.link.index)) {
                        edges.push(self.edge(e, a, b));
                    }
                }
            }
        }
        TraceGraph { nodes, levels, edges, truncated }
    }

    /// Elements of a scope (document alias or fragment subtree) passing the filter.
    pub fn scope(&self, root: Option<FragmentId>, filter: &TraceFilter) -> Vec<FragmentId> {
        let ids: Vec<FragmentId> = match root {
            Some(r) => self.ws.walk(r),
            None => (0..self.ws.fragments.len()).collect(),
        };
        ids.into_iter().filter(|&id| !self.ws.is_external(id) || root.is_some()).filter(|&id| self.matches(id, filter)).collect()
    }

    /// Trace matrix (TRC-002): relations from `rows` to `cols` (and back with `both`).
    pub fn matrix(&self, rows: &[FragmentId], cols: &[FragmentId], filter: &TraceFilter, both: bool) -> TraceMatrix {
        let col_index: HashMap<FragmentId, usize> = cols.iter().enumerate().map(|(i, c)| (*c, i)).collect();
        let row_index: HashMap<FragmentId, usize> = rows.iter().enumerate().map(|(i, r)| (*r, i)).collect();
        let mut cells: BTreeMap<(usize, usize), Vec<String>> = BTreeMap::new();
        let mut suspect: HashSet<(usize, usize)> = HashSet::new();
        for (ri, &r) in rows.iter().enumerate() {
            for e in self.outgoing(r) {
                if let Some(&ci) = col_index.get(&e.to) {
                    if Self::rel_ok(filter, &e.rel) {
                        cells.entry((ri, ci)).or_default().push(e.rel.clone());
                        if self.edge(e, 0, 0).suspect {
                            suspect.insert((ri, ci));
                        }
                    }
                }
            }
        }
        if both {
            for (ci, &c) in cols.iter().enumerate() {
                for e in self.outgoing(c) {
                    if let Some(&ri) = row_index.get(&e.to) {
                        if Self::rel_ok(filter, &e.rel) {
                            cells.entry((ri, ci)).or_default().push(format!("←{}", e.rel));
                            if self.edge(e, 0, 0).suspect {
                                suspect.insert((ri, ci));
                            }
                        }
                    }
                }
            }
        }
        let covered_rows: HashSet<usize> = cells.keys().map(|k| k.0).collect();
        let covered_cols: HashSet<usize> = cells.keys().map(|k| k.1).collect();
        TraceMatrix {
            rows: rows.iter().map(|&r| self.node(r)).collect(),
            cols: cols.iter().map(|&c| self.node(c)).collect(),
            cells: cells
                .into_iter()
                .map(|((row, col), mut rels)| {
                    rels.sort();
                    rels.dedup();
                    TraceCell { row, col, rels, suspect: suspect.contains(&(row, col)) }
                })
                .collect(),
            uncovered_rows: (0..rows.len()).filter(|i| !covered_rows.contains(i)).collect(),
            uncovered_cols: (0..cols.len()).filter(|i| !covered_cols.contains(i)).collect(),
        }
    }

    /// Elements transitively affected by a change of `start` (TRC-004): the
    /// sources of relations to `start` or – since a fragment record includes
    /// the subtree – to one of its ancestors, and so on.
    pub fn impact(&self, start: FragmentId, filter: &TraceFilter, max_depth: usize) -> Vec<ImpactEntry> {
        let mut seen: HashSet<FragmentId> = HashSet::from([start]);
        let mut out = Vec::new();
        let mut frontier = vec![start];
        for depth in 1..=max_depth {
            let mut next = Vec::new();
            for &id in &frontier {
                // The element and its ancestors: a relation to an enclosing
                // fragment (record /fragment) covers this element too.
                let mut targets = vec![(id, false)];
                let mut cur = self.ws.get(id).parent;
                while let Some(p) = cur {
                    targets.push((p, true));
                    cur = self.ws.get(p).parent;
                }
                for (t, via_parent) in targets {
                    for e in self.incoming(t) {
                        if !Self::rel_ok(filter, &e.rel) {
                            continue;
                        }
                        if via_parent && self.ws.link(e.link).uri.record != RecordType::Fragment {
                            continue;
                        }
                        if seen.insert(e.from) && self.matches(e.from, filter) {
                            out.push(ImpactEntry { node: self.node(e.from), depth, rel: e.rel.clone(), via: self.node(t), suspect: self.edge(e, 0, 0).suspect });
                            next.push(e.from);
                        }
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            frontier = next;
        }
        out
    }

    /// Elements of the scope without a relation of the given types (TRC-005);
    /// with empty `rels` elements without any relation (orphans).
    pub fn uncovered(&self, scope: &[FragmentId], rels: &[String], dir: Direction) -> Vec<TraceNode> {
        let has = |edges: &[RawEdge]| edges.iter().any(|e| rels.is_empty() || rels.contains(&e.rel));
        scope
            .iter()
            .filter(|&&id| {
                let o = dir != Direction::In && has(self.outgoing(id));
                let i = dir != Direction::Out && has(self.incoming(id));
                !(o || i)
            })
            .map(|&id| self.node(id))
            .collect()
    }

    /// Number of relations per type at an element (TRC-007).
    pub fn counts(&self, id: FragmentId) -> Vec<RelationCount> {
        let mut m: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        for e in self.outgoing(id) {
            m.entry(&e.rel).or_default().1 += 1;
        }
        for e in self.incoming(id) {
            m.entry(&e.rel).or_default().0 += 1;
        }
        m.into_iter().map(|(rel, (incoming, outgoing))| RelationCount { rel: rel.to_string(), incoming, outgoing }).collect()
    }

    /// Values for the filter controls: relation types, element kinds, meta types, documents, views.
    pub fn facets(&self) -> TraceFacets {
        let ws = self.ws;
        let mut f = TraceFacets::default();
        for es in self.out.values() {
            for e in es {
                f.rels.insert(e.rel.clone());
            }
        }
        for frag in &ws.fragments {
            if ws.is_external(frag.id) {
                continue;
            }
            f.kinds.insert(kind_name(ws, frag.id));
            if let Some(t) = frag.meta_str("type") {
                f.types.insert(t.to_string());
            }
            if frag.is_article() {
                f.documents.insert(frag.alias.clone());
            }
            for v in frag.meta_list("view") {
                f.views.insert(v);
            }
        }
        f
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceCell {
    pub row: usize,
    pub col: usize,
    /// Relation types; `←rel` for relations from the column to the row.
    pub rels: Vec<String>,
    pub suspect: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceMatrix {
    pub rows: Vec<TraceNode>,
    pub cols: Vec<TraceNode>,
    pub cells: Vec<TraceCell>,
    /// Rows/columns without any relation (highlighted, TRC-002).
    pub uncovered_rows: Vec<usize>,
    pub uncovered_cols: Vec<usize>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImpactEntry {
    pub node: TraceNode,
    /// Steps from the changed element.
    pub depth: usize,
    pub rel: String,
    /// The element the relation points to (the changed one, an ancestor or an affected one).
    pub via: TraceNode,
    pub suspect: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationCount {
    pub rel: String,
    pub incoming: usize,
    pub outgoing: usize,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceFacets {
    pub rels: std::collections::BTreeSet<String>,
    pub kinds: std::collections::BTreeSet<String>,
    pub types: std::collections::BTreeSet<String>,
    pub documents: std::collections::BTreeSet<String>,
    pub views: std::collections::BTreeSet<String>,
}

/// PlantUML object diagram of a relation graph (TRC-009): one object per
/// element (stereotype = meta type or kind, the document path as field),
/// one arrow per relation; suspect relations dashed with ⚠. The start
/// element is highlighted.
pub fn plantuml(g: &TraceGraph) -> String {
    let label = |s: &str| s.replace(['"', '\n', '\r'], " ").trim().to_string();
    let mut out = String::from("@startuml\n");
    if let Some(start) = g.nodes.first() {
        out.push_str(&format!("' Relationsgraph von {} (VisualDocDir)\n", label(&start.name)));
    }
    out.push_str("left to right direction\nskinparam objectBorderColor #555555\nskinparam objectBackgroundColor #FFFFFF\n");
    for (i, n) in g.nodes.iter().enumerate() {
        let name = match &n.short_name {
            Some(s) if !s.is_empty() => format!("**{}** {}", label(s), label(&n.name)),
            _ => label(&n.name),
        };
        let st = label(n.meta_type.as_deref().unwrap_or(&n.kind));
        let color = if i == 0 { " #FFF4C2" } else { "" };
        out.push_str(&format!("object \"{name}\" as n{i} <<{st}>>{color}\n"));
        let place = match &n.document {
            Some(d) if !n.alias_path.starts_with(d.as_str()) => format!("{d}: {}", n.alias_path),
            _ => n.alias_path.clone(),
        };
        if !place.is_empty() {
            out.push_str(&format!("n{i} : {}\n", label(&place)));
        }
    }
    for e in &g.edges {
        if e.suspect {
            out.push_str(&format!("n{} ..> n{} #CC6600 : ⚠ {}\n", e.from, e.to, label(&e.rel)));
        } else {
            out.push_str(&format!("n{} --> n{} : {}\n", e.from, e.to, label(&e.rel)));
        }
    }
    out.push_str("@enduml\n");
    out
}

/// A change of one relation in the graph (TRC-008).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum RelationChange {
    /// Point the relation to another element (a pinned `rev=` is dropped).
    Retarget { urn: String },
    /// Change the relation type (`rel=`).
    SetRel { rel: String },
    /// Remove the relation (only `relations.list` / `relations.json`).
    Remove,
}

/// Sets (`Some`) or removes (`None`) a query parameter of a written link,
/// keeping everything else as written.
pub fn set_param(raw: &str, key: &str, value: Option<&str>) -> String {
    let (base, query) = match raw.split_once('?') {
        Some((b, q)) => (b, q),
        None => (raw, ""),
    };
    let mut parts: Vec<String> = query.split('&').filter(|p| !p.is_empty()).map(str::to_string).collect();
    let pos = parts.iter().position(|p| p.split('=').next() == Some(key));
    match (pos, value) {
        (Some(i), Some(v)) => parts[i] = format!("{key}={v}"),
        (Some(i), None) => {
            parts.remove(i);
        }
        (None, Some(v)) => parts.push(format!("{key}={v}")),
        (None, None) => {}
    }
    if parts.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", parts.join("&"))
    }
}

/// Valid relation type: letters, digits, `-`, `_`, `.`.
fn valid_rel(rel: &str) -> bool {
    !rel.is_empty() && rel.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Adds a relation from `from` to the element `urn` of type `rel` (TRC-008)
/// as an entry of `relations.list` (or `relations.json`).
pub fn plan_add_relation(ws: &Workspace, from: FragmentId, urn: &str, rel: &str) -> crate::structure::PlanResult<crate::structure::Plan> {
    if !valid_rel(rel) {
        return Err(format!("invalid relation type: {rel}"));
    }
    if ws.by_urn(urn).is_empty() {
        return Err("target not found".into());
    }
    if ws.get(from).urn.as_deref() == Some(urn) {
        return Err("an element cannot relate to itself".into());
    }
    let entry = format!("dd:{urn}?rel={rel}");
    let exists = ws.outgoing(from).into_iter().any(|r| {
        let l = ws.link(r);
        r.kind == LinkKind::Relation && l.uri.urn == urn && l.uri.rel() == Some(rel)
    });
    if exists {
        return Err("the relation already exists".into());
    }
    crate::ops::plan_relations(ws, from, &[entry], &[])
}

/// Changes or removes the relation at `file`:`line` of `from` pointing to
/// `urn` (TRC-008). Relations in `relations.list`/`.json` are rewritten
/// there; links in the text keep their place and only their URI changes
/// (removing them is left to the text, where the link text stays).
pub fn plan_edit_relation(
    ws: &Workspace,
    from: FragmentId,
    file: &str,
    line: u32,
    urn: &str,
    change: &RelationChange,
) -> crate::structure::PlanResult<crate::structure::Plan> {
    let r = ws
        .outgoing(from)
        .into_iter()
        .find(|r| {
            let l = ws.link(*r);
            l.file == file && l.start.line == line && l.uri.urn == urn
        })
        .ok_or("relation not found")?;
    let l = ws.link(r);
    let raw = match change {
        RelationChange::Retarget { urn: to } => {
            if ws.by_urn(to).is_empty() {
                return Err("target not found".into());
            }
            if ws.get(from).urn.as_deref() == Some(to.as_str()) {
                return Err("an element cannot relate to itself".into());
            }
            set_param(&l.raw.replacen(&l.uri.urn, to, 1), "rev", None)
        }
        RelationChange::SetRel { rel } => {
            if !valid_rel(rel) {
                return Err(format!("invalid relation type: {rel}"));
            }
            set_param(&l.raw, "rel", Some(rel))
        }
        RelationChange::Remove => String::new(),
    };
    match r.kind {
        LinkKind::Relation => {
            let remove = [l.raw.clone()];
            let add: Vec<String> = if raw.is_empty() { vec![] } else { vec![raw] };
            crate::ops::plan_relations(ws, from, &add, &remove)
        }
        LinkKind::Text if !raw.is_empty() => {
            let path = ws.get(from).dir.join(&l.file);
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if text.get(l.start.byte..l.end.byte) != Some(l.raw.as_str()) {
                return Err("the file changed; reload and try again".into());
            }
            let mut plan = crate::structure::Plan::default();
            plan.edits.push(crate::structure::edit(&path, &text, l.start.byte, l.end.byte, raw));
            plan.focus = Some(ws.get(from).dir.clone());
            Ok(plan)
        }
        LinkKind::Text => Err("links in the text are removed in the text".into()),
        _ => Err("this link cannot be changed here".into()),
    }
}

/// Confirms a suspect relation (TRC-003): sets `rev=` of the link at
/// `file`:`line` of fragment `from` to the current revision of its target
/// (DocDir mechanism, REF-008). Links without `rev=` get one.
pub fn plan_confirm(
    ws: &Workspace,
    revs: &Revisions,
    from: FragmentId,
    file: &str,
    line: u32,
    urn: &str,
) -> crate::structure::PlanResult<crate::structure::Plan> {
    let r = ws
        .outgoing(from)
        .into_iter()
        .find(|r| {
            let l = ws.link(*r);
            l.file == file && l.start.line == line && l.uri.urn == urn
        })
        .ok_or("relation not found")?;
    let l = ws.link(r);
    let current = revs.get(&l.uri.urn, &l.uri.record).ok_or("no revision of the target known – build the document (stage full) first")?;
    let raw = match l.uri.rev() {
        Some(p) if p == current => return Err("the relation is already confirmed".into()),
        Some(p) => l.raw.replace(&format!("rev={p}"), &format!("rev={current}")),
        None => format!("{}{}rev={current}", l.raw, if l.raw.contains('?') { '&' } else { '?' }),
    };
    let path = ws.get(from).dir.join(&l.file);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if text.get(l.start.byte..l.end.byte) != Some(l.raw.as_str()) {
        return Err("the file changed; reload and try again".into());
    }
    let mut plan = crate::structure::Plan::default();
    plan.edits.push(crate::structure::edit(&path, &text, l.start.byte, l.end.byte, raw));
    plan.focus = Some(ws.get(from).dir.clone());
    Ok(plan)
}
