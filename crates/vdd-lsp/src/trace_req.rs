//! Requests for traceability (TRC-001 … TRC-005, TRC-007 … TRC-010, REF-012):
//! graph, matrix, impact, coverage, filter values, confirming suspect
//! relations, editing relations in the graph, the graph as PlantUML and the
//! traceability diff between Git states.

use std::path::PathBuf;

use serde::Deserialize;
use vdd_core::structure::{NewContent, Placement, Plan};
use vdd_core::trace::{self, Direction, RelationChange, TraceFacets, TraceFilter, TraceGraph, TraceIndex, TraceMatrix, TraceNode};

use crate::state::State;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphParams {
    pub dir: PathBuf,
    #[serde(default = "default_depth")]
    pub depth: usize,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub filter: TraceFilter,
}

fn default_depth() -> usize {
    2
}

/// A range of elements: a document or fragment subtree (`dir`), or the whole workspace.
#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ScopeParams {
    pub dir: Option<PathBuf>,
    pub filter: TraceFilter,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixParams {
    pub rows: ScopeParams,
    pub cols: ScopeParams,
    /// Relation types and `links`.
    #[serde(default)]
    pub filter: TraceFilter,
    /// Also relations from columns to rows.
    #[serde(default = "yes")]
    pub both: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageParams {
    pub scope: ScopeParams,
    /// Relation types that count as coverage; empty = any relation (orphans).
    #[serde(default)]
    pub rels: Vec<String>,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub links: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImpactParams {
    pub dir: PathBuf,
    #[serde(default)]
    pub filter: TraceFilter,
    #[serde(default = "default_impact_depth")]
    pub depth: usize,
}

fn default_impact_depth() -> usize {
    10
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmParams {
    /// Source fragment of the relation.
    pub dir: PathBuf,
    pub file: String,
    pub line: u32,
    pub urn: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphDiagramParams {
    pub graph: GraphParams,
    /// Fragment next to which the diagram is inserted.
    pub anchor: PathBuf,
    #[serde(default = "after")]
    pub placement: Placement,
    #[serde(default)]
    pub caption: String,
}

fn after() -> Placement {
    Placement::After
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddRelationParams {
    /// Source fragment.
    pub dir: PathBuf,
    /// Target URN.
    pub urn: String,
    pub rel: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditRelationParams {
    pub dir: PathBuf,
    pub file: String,
    pub line: u32,
    pub urn: String,
    pub change: RelationChange,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffParams {
    /// Git revision of the base (branch, tag, commit).
    pub rev: String,
    #[serde(default)]
    pub filter: TraceFilter,
}

impl State {
    /// German texts of the traceability errors.
    fn localize_trace(&self, e: String) -> String {
        if !self.de() {
            return e;
        }
        match e.as_str() {
            "relation not found" => "Relation nicht gefunden.".into(),
            "the relation is already confirmed" => "Die Relation ist bereits bestätigt.".into(),
            "the file changed; reload and try again" => "Die Datei hat sich geändert; bitte neu laden.".into(),
            "target not found" => "Ziel nicht gefunden.".into(),
            "an element cannot relate to itself" => "Ein Element kann keine Relation auf sich selbst haben.".into(),
            "the relation already exists" => "Die Relation gibt es bereits.".into(),
            "links in the text are removed in the text" => "Links im Text werden im Text entfernt (der Linktext bleibt dort stehen).".into(),
            "this link cannot be changed here" => "Dieser Link kann hier nicht geändert werden.".into(),
            s if s.starts_with("no revision") => "Keine Revision des Ziels bekannt – zuerst das Dokument bauen (Stufe „full“).".into(),
            s if s.starts_with("invalid relation type: ") => format!("Ungültiger Relationstyp: {}", &s["invalid relation type: ".len()..]),
            s if s.starts_with("invalid revision: ") => format!("Ungültiger Git-Stand: {}", &s["invalid revision: ".len()..]),
            s if s.starts_with("unknown revision: ") => format!("Unbekannter Git-Stand: {}", &s["unknown revision: ".len()..]),
            s if s.starts_with("no default branch") => "Kein Standard-Branch (main/master) gefunden – bitte einen Git-Stand eingeben.".into(),
            _ => e,
        }
    }

    /// The relation graph as PlantUML object diagram (TRC-009).
    pub fn trace_plantuml(&self, p: &GraphParams) -> Result<String, String> {
        Ok(trace::plantuml(&self.trace_graph(p)?))
    }

    /// Inserts the relation graph as `object.plantuml` fragment (TRC-009).
    pub fn plan_graph_diagram(&self, p: &GraphDiagramParams) -> Result<Plan, String> {
        let source = self.trace_plantuml(&p.graph)?;
        let anchor = self.fragment_at(&p.anchor)?;
        let content = NewContent::Diagram { ext: "plantuml".into(), source, caption: p.caption.clone() };
        vdd_core::structure::plan_insert(&self.ws, anchor, p.placement, &content).map_err(|e| self.localize_trace(e))
    }

    /// New relation from the graph (TRC-008).
    pub fn plan_add_relation(&self, p: &AddRelationParams) -> Result<Plan, String> {
        let id = self.fragment_at(&p.dir)?;
        trace::plan_add_relation(&self.ws, id, &p.urn, &p.rel).map_err(|e| self.localize_trace(e))
    }

    /// Changes or removes a relation from the graph (TRC-008).
    pub fn plan_edit_relation(&self, p: &EditRelationParams) -> Result<Plan, String> {
        let id = self.fragment_at(&p.dir)?;
        trace::plan_edit_relation(&self.ws, id, &p.file, p.line, &p.urn, &p.change).map_err(|e| self.localize_trace(e))
    }

    /// Relations compared with a Git revision (TRC-010).
    pub fn trace_diff(&self, p: &DiffParams) -> Result<vdd_core::trace_diff::TraceDiff, String> {
        let revs = if self.revisions.is_empty() { None } else { Some(&self.revisions) };
        vdd_core::trace_diff::diff_rev(&self.ws, revs, &p.filter, p.rev.trim()).map_err(|e| self.localize_trace(e))
    }

    fn index(&self, links: bool) -> TraceIndex<'_> {
        let revs = if self.revisions.is_empty() { None } else { Some(&self.revisions) };
        TraceIndex::new(&self.ws, revs, links)
    }

    fn scope_ids(&self, idx: &TraceIndex<'_>, s: &ScopeParams) -> Result<Vec<usize>, String> {
        let root = match &s.dir {
            Some(d) => Some(self.fragment_at(d)?),
            None => None,
        };
        Ok(idx.scope(root, &s.filter))
    }

    pub fn trace_graph(&self, p: &GraphParams) -> Result<TraceGraph, String> {
        let id = self.fragment_at(&p.dir)?;
        Ok(self.index(p.filter.links).graph(id, p.depth.clamp(1, 6), p.direction, &p.filter))
    }

    pub fn trace_matrix(&self, p: &MatrixParams) -> Result<TraceMatrix, String> {
        let idx = self.index(p.filter.links);
        let rows = self.scope_ids(&idx, &p.rows)?;
        let cols = self.scope_ids(&idx, &p.cols)?;
        // Large matrices are not readable; the editor asks to narrow the filter.
        if rows.len() * cols.len() > 250_000 {
            return Err(if self.de() {
                format!("Die Matrix wäre zu groß ({} × {}); bitte Bereiche oder Filter einschränken.", rows.len(), cols.len())
            } else {
                format!("the matrix would be too large ({} × {}); narrow scopes or filters", rows.len(), cols.len())
            });
        }
        Ok(idx.matrix(&rows, &cols, &p.filter, p.both))
    }

    pub fn trace_coverage(&self, p: &CoverageParams) -> Result<Vec<TraceNode>, String> {
        let idx = self.index(p.links);
        let scope = self.scope_ids(&idx, &p.scope)?;
        Ok(idx.uncovered(&scope, &p.rels, p.direction))
    }

    pub fn trace_impact(&self, p: &ImpactParams) -> Result<Vec<trace::ImpactEntry>, String> {
        let id = self.fragment_at(&p.dir)?;
        Ok(self.index(p.filter.links).impact(id, &p.filter, p.depth.clamp(1, 20)))
    }

    pub fn trace_facets(&self) -> TraceFacets {
        self.index(true).facets()
    }

    pub fn plan_confirm_relation(&self, p: &ConfirmParams) -> Result<Plan, String> {
        let id = self.fragment_at(&p.dir)?;
        trace::plan_confirm(&self.ws, &self.revisions, id, &p.file, p.line, &p.urn).map_err(|e| self.localize_trace(e))
    }
}
