//! Swapping numbered IDs with a preview of the dependencies
//! (`vdd/swapImpact`, `vdd/planSwapIds`; STR-016). The server only plans.
//!
//! dd:urn:uuid:fbe1ec71-ae1f-4026-b346-91a61d0855bd?rel=implement

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use vdd_core::structure::Plan;
use vdd_core::swap::{self, Mention};

use crate::state::State;
use crate::structure_ops::{FragmentRef, ImpactItem};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapParams {
    /// The fragment whose ID moves …
    pub dir: PathBuf,
    /// … and the sibling it swaps with.
    pub other: PathBuf,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapPlanParams {
    pub dir: PathBuf,
    pub other: PathBuf,
    /// Mentions to replace, as `vdd/swapImpact` returned them.
    #[serde(default)]
    pub mentions: Vec<Mention>,
}

/// A mention with the fragment (or source file) it is in.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MentionView {
    #[serde(flatten)]
    pub mention: Mention,
    /// Speaking name of the fragment, or the file name for source code.
    pub place: String,
    /// Document (alias path) or `null` for source code.
    pub alias_path: Option<String>,
}

/// The preview shown before a swap (STR-016).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapImpactView {
    pub a: FragmentRef,
    pub b: FragmentRef,
    pub id_a: String,
    pub id_b: String,
    /// Links to both fragments: they stay valid and show the new IDs.
    pub links: Vec<ImpactItem>,
    pub mentions: Vec<MentionView>,
    /// Reference labels left unchanged (they are names inside the text only).
    pub labels: usize,
}

impl State {
    fn localize_swap(&self, e: String) -> String {
        if !self.de() {
            return e;
        }
        let de = match e.as_str() {
            "choose two different fragments to swap" => "Bitte zwei verschiedene Fragmente zum Tauschen wählen.",
            "only fragments on the same level can swap their IDs" => "Nur Fragmente derselben Ebene können ihre IDs tauschen.",
            "imported and external documents are read-only" => "Importierte und externe Dokumente sind schreibgeschützt.",
            "only fragments with numbered IDs can swap their IDs" => "Nur Fragmente mit fortlaufenden IDs können ihre IDs tauschen.",
            "the IDs belong to different series" => "Die IDs gehören zu verschiedenen Reihen.",
            "the ID is set in alias.txt; please edit it there" => "Die ID steht in alias.txt; bitte dort ändern.",
            _ => return self.localize_ops(e),
        };
        de.to_string()
    }

    /// Links and mentions affected by swapping two IDs (STR-016): the loaded
    /// documents and the source files with DocDir links.
    pub fn swap_impact(&self, p: &SwapParams) -> Result<SwapImpactView, String> {
        let (a, b) = (self.fragment_at(&p.dir)?, self.fragment_at(&p.other)?);
        let impact = swap::swap_impact(&self.ws, a, b).map_err(|e| self.localize_swap(e))?;
        let mut mentions: Vec<MentionView> = impact
            .mentions
            .into_iter()
            .map(|m| {
                let f = m.path.parent().and_then(|d| self.ws.fragment_by_dir(d));
                MentionView {
                    place: f.map(|f| self.fragment_ref(f).name).unwrap_or_default(),
                    alias_path: f.map(|f| self.ws.alias_path(f)),
                    mention: m,
                }
            })
            .collect();
        let mut labels = impact.labels;
        // Source code with DocDir links (TRC-006): comments often name the ID too.
        let mut files: Vec<PathBuf> = self.code.links.values().filter_map(|v| v.first()).map(|c| c.path.clone()).collect();
        files.sort();
        for path in files {
            // From disk, as the plan checks it.
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            if !text.contains(impact.id_a.as_str()) && !text.contains(impact.id_b.as_str()) {
                continue;
            }
            let (found, l) = swap::mentions_in(&path, &text, &impact.id_a, &impact.id_b);
            labels += l;
            let place = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            mentions.extend(found.into_iter().map(|m| MentionView { mention: m, place: place.clone(), alias_path: None }));
        }
        let links = impact
            .links
            .into_iter()
            .map(|i| ImpactItem { id: i.id, kind: i.kind, rel: i.rel, from: self.fragment_ref(i.from), to: self.fragment_ref(i.to) })
            .collect();
        Ok(SwapImpactView { a: self.fragment_ref(a), b: self.fragment_ref(b), id_a: impact.id_a, id_b: impact.id_b, links, mentions, labels })
    }

    /// Plans the swap with the chosen mentions (STR-016); one plan, undo in one step.
    pub fn plan_swap_ids(&self, p: &SwapPlanParams) -> Result<Plan, String> {
        let (a, b) = (self.fragment_at(&p.dir)?, self.fragment_at(&p.other)?);
        swap::plan_swap_ids(&self.ws, a, b, &p.mentions, Some(self.lineage_file(&p.dir))).map_err(|e| self.localize_swap(e))
    }
}
