//! Requests for structure operations (`vdd/planInsert`, `vdd/planMove`,
//! `vdd/deleteImpact`, `vdd/planDelete`, `vdd/searchFragments`).
//! The server only plans; the client executes the plan.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vdd_core::naming::{self, element_kind, ElementKind};
use vdd_core::structure::{self, LinkId, NewContent, Placement, Plan, Resolution};
use vdd_core::{FragmentId, LinkKind};

use crate::state::State;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InsertParams {
    /// Directory of the anchor fragment.
    pub dir: PathBuf,
    pub placement: Placement,
    pub content: NewContent,
    /// Name chosen in the create dialog (STR-015); default: from the title.
    #[serde(default)]
    pub alias: Option<String>,
    /// Meta fields entered in the create dialog; default: as the neighbour.
    #[serde(default)]
    pub meta: Option<std::collections::BTreeMap<String, serde_json::Value>>,
    /// Directory of the fragment type (SCH-009).
    #[serde(default)]
    pub fragment_type: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveParams {
    pub dir: PathBuf,
    pub anchor: PathBuf,
    pub placement: Placement,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirParams {
    pub dir: PathBuf,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteParams {
    pub dir: PathBuf,
    pub resolutions: Vec<LinkResolution>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkResolution {
    pub id: LinkId,
    pub resolution: Resolution,
}

#[derive(Debug, Deserialize)]
pub struct SearchParams {
    pub query: String,
    /// Element filters of the target search (REF-012).
    #[serde(default)]
    pub filter: Option<vdd_core::trace::TraceFilter>,
}

/// Summary of a fragment for dialogs and pickers.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FragmentRef {
    pub urn: Option<String>,
    pub name: String,
    pub alias_path: String,
    pub kind: ElementKind,
    pub dir: PathBuf,
}

/// One affected link for the delete dialog (DEL-001).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImpactItem {
    pub id: LinkId,
    pub kind: LinkKind,
    pub rel: Option<String>,
    pub from: FragmentRef,
    pub to: FragmentRef,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteImpact {
    pub target: FragmentRef,
    /// Fragments deleted with it (subtree).
    pub count: usize,
    pub links: Vec<ImpactItem>,
}

impl State {
    pub(crate) fn fragment_at(&self, dir: &Path) -> Result<FragmentId, String> {
        self.ws
            .fragment_by_dir(dir)
            .ok_or_else(|| format!("{}: {}", if self.de() { "kein Fragment" } else { "no fragment" }, dir.display()))
    }

    pub fn fragment_ref(&self, id: FragmentId) -> FragmentRef {
        let f = self.ws.get(id);
        FragmentRef {
            urn: f.urn.clone(),
            name: naming::display_name(f),
            alias_path: self.ws.alias_path(id),
            kind: element_kind(f),
            dir: f.dir.clone(),
        }
    }

    pub fn plan_insert(&self, p: &InsertParams) -> Result<Plan, String> {
        if p.alias.is_none() && p.meta.is_none() && p.fragment_type.is_none() {
            return structure::plan_insert(&self.ws, self.fragment_at(&p.dir)?, p.placement, &p.content).map_err(|e| self.localize(e));
        }
        self.plan_insert_with(&p.dir, p.placement, &p.content, p.alias.as_deref(), p.meta.as_ref(), p.fragment_type.as_deref())
    }

    pub fn plan_move(&self, p: &MoveParams) -> Result<Plan, String> {
        structure::plan_move(&self.ws, self.fragment_at(&p.dir)?, self.fragment_at(&p.anchor)?, p.placement).map_err(|e| self.localize(e))
    }

    /// Renames the numbered IDs of a level to one more digit.
    pub fn plan_widen_ids(&self, p: &DirParams) -> Result<Plan, String> {
        structure::plan_widen_ids(&self.ws, self.fragment_at(&p.dir)?, Some(self.lineage_file(&p.dir))).map_err(|e| self.localize(e))
    }

    /// German messages for planning errors of vdd-core.
    pub(crate) fn localize(&self, e: String) -> String {
        if !self.de() {
            return e;
        }
        if let Some(rest) = e.strip_prefix("ID width exhausted: ") {
            let id = rest.split(' ').next().unwrap_or("");
            return format!("Die Stellenzahl der IDs reicht nicht: {id} würde falsch einsortiert. Bitte zuerst über ⋯ → „IDs erweitern“ die IDs dieser Ebene verlängern.");
        }
        if let Some(rest) = e.strip_prefix("alias '") {
            let alias = rest.split('\'').next().unwrap_or("");
            return format!("Am Ziel gibt es bereits ein Element mit dem Alias '{alias}'.");
        }
        if let Some(rest) = e.strip_prefix("unsupported image format: ") {
            return format!("Bildformat '{rest}' wird nicht unterstützt (PNG, JPEG, SVG, PDF, PlantUML, Graphviz, ditaa, Pikchr).");
        }
        match e.as_str() {
            "the document root has no siblings" => "Neben der Dokumentwurzel kann nichts eingefügt werden.".into(),
            "a fragment cannot be moved into itself" => "Ein Element kann nicht in sich selbst verschoben werden.".into(),
            "the document root cannot be moved" => "Die Dokumentwurzel kann nicht verschoben werden.".into(),
            "the order of these fragments is given by their names" => "Die Reihenfolge dieser Elemente ergibt sich aus ihren Namen (DocDir sortiert sie); verschieben lässt sich hier nur in einen anderen Abschnitt.".into(),
            "the document root cannot be deleted here" => "Die Dokumentwurzel kann hier nicht gelöscht werden.".into(),
            "the document root has no IDs" | "this level does not use numbered IDs" => "Diese Ebene verwendet keine fortlaufenden IDs.".into(),
            _ => e,
        }
    }

    pub fn delete_impact(&self, p: &DirParams) -> Result<DeleteImpact, String> {
        let id = self.fragment_at(&p.dir)?;
        let links = structure::delete_impact(&self.ws, id)
            .into_iter()
            .map(|i| ImpactItem { id: i.id, kind: i.kind, rel: i.rel, from: self.fragment_ref(i.from), to: self.fragment_ref(i.to) })
            .collect();
        Ok(DeleteImpact { target: self.fragment_ref(id), count: self.ws.walk(id).len(), links })
    }

    pub fn plan_delete(&self, p: &DeleteParams) -> Result<Plan, String> {
        let id = self.fragment_at(&p.dir)?;
        let res: Vec<(LinkId, Resolution)> = p.resolutions.iter().map(|r| (r.id.clone(), r.resolution.clone())).collect();
        structure::plan_delete(&self.ws, id, &res, Some(self.lineage_file(&p.dir))).map_err(|e| self.localize(e))
    }

    /// `.vdd/lineage.jsonl` in the Git repository (or workspace folder) of `dir`.
    pub(crate) fn lineage_file(&self, dir: &Path) -> PathBuf {
        let repo = dir
            .ancestors()
            .find(|a| a.join(".git").exists())
            .map(Path::to_path_buf)
            .or_else(|| self.folders.iter().find(|f| dir.starts_with(f)).cloned())
            .unwrap_or_else(|| dir.to_path_buf());
        repo.join(".vdd").join("lineage.jsonl")
    }

    /// Fragments matching a query (same syntax as workspace symbols).
    pub fn search_fragments(&self, query: &str, filter: Option<&vdd_core::trace::TraceFilter>) -> Vec<FragmentRef> {
        let ids = self.workspace_symbol_ids(query);
        let ids: Vec<FragmentId> = match filter {
            Some(f) => {
                let idx = vdd_core::trace::TraceIndex::new(&self.ws, None, false);
                ids.into_iter().filter(|id| idx.matches(*id, f)).collect()
            }
            None => ids,
        };
        ids.into_iter().take(100).map(|id| self.fragment_ref(id)).collect()
    }
}
