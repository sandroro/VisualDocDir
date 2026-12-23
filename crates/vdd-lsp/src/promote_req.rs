//! Tables, images and diagrams of a text become fragments of their own
//! (`vdd/promoteInfo`, `vdd/planPromote`; STR-018). The server only plans.
//!
//! dd:117c68c7-47e2-4cce-9940-0bfcae738f29?rel=implement

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use vdd_core::promote::{self, LinkChoice, Options, Parts, Promotion};
use vdd_core::structure::{LinkId, Plan};

use crate::state::State;
use crate::structure_ops::{FragmentRef, ImpactItem};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromoteParams {
    pub dir: PathBuf,
    /// Markdown before the object, the object and the Markdown after it.
    #[serde(flatten)]
    pub parts: Parts,
}

#[derive(Debug, Deserialize)]
pub struct LinkChoiceParam {
    pub id: LinkId,
    pub choice: LinkChoice,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromotePlanParams {
    pub dir: PathBuf,
    #[serde(flatten)]
    pub parts: Parts,
    #[serde(default)]
    pub options: Options,
    /// Links that do not stay on the original text (default: keep).
    #[serde(default)]
    pub links: Vec<LinkChoiceParam>,
}

/// What the dialog shows before anything changes.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromoteInfo {
    #[serde(flatten)]
    pub promotion: Promotion,
    /// The original fragment, parent of the new ones.
    pub target: FragmentRef,
    pub links: Vec<ImpactItem>,
}

impl State {
    fn localize_promote(&self, e: String) -> String {
        if !self.de() {
            return e;
        }
        if let Some(name) = e.strip_prefix("the name '").and_then(|r| r.strip_suffix("' is already used on this level")) {
            return format!("Den Namen „{name}“ gibt es auf dieser Ebene schon.");
        }
        let de = match e.as_str() {
            "there is no table, image or diagram at the cursor" => "Am Cursor steht keine Tabelle, kein Bild und kein Diagramm.",
            "the diagram is empty" => "Das Diagramm ist leer.",
            "the address of the image is missing" => "Die Adresse des Bildes fehlt.",
            "only base64 images can be converted" => "Eingebettete Bilder lassen sich nur umwandeln, wenn sie base64-kodiert sind.",
            "only images stored with the document can be converted; save the image locally first" => "Nur beim Dokument gespeicherte Bilder lassen sich umwandeln. Bitte das Bild zuerst lokal speichern.",
            "generated texts cannot be converted" => "Erzeugte Texte lassen sich nicht umwandeln.",
            "only objects in Markdown texts can be converted" => "Nur Objekte in Markdown-Texten lassen sich umwandeln.",
            "the text places its subfragments itself (placeholder); the order would change" => "Der Text legt den Platz seiner Unterelemente selbst fest (Platzhalter); die Reihenfolge würde sich ändern.",
            "there is no free sort prefix before the subfragments" => "Vor den Unterelementen ist kein Sortierpräfix frei.",
            "this table cannot be stored as CSV" => "Diese Tabelle lässt sich nicht als CSV speichern.",
            "there is no text after the object" => "Nach dem Objekt steht kein Text.",
            "the links have changed; please run the operation again" => "Die Links haben sich geändert; bitte erneut ausführen.",
            _ => return self.localize_ops(e),
        };
        de.to_string()
    }

    /// What converting the object creates and which links point to its text.
    pub fn promote_info(&self, p: &PromoteParams) -> Result<PromoteInfo, String> {
        let id = self.fragment_at(&p.dir)?;
        let promotion = promote::promotion(&self.ws, id, &p.parts).map_err(|e| self.localize_promote(e))?;
        let links = promotion
            .links
            .iter()
            .map(|i| ImpactItem { id: i.id.clone(), kind: i.kind, rel: i.rel.clone(), from: self.fragment_ref(i.from), to: self.fragment_ref(i.to) })
            .collect();
        Ok(PromoteInfo { promotion, target: self.fragment_ref(id), links })
    }

    /// Plans the conversion as one plan, so one undo restores everything.
    pub fn plan_promote(&self, p: &PromotePlanParams) -> Result<Plan, String> {
        let id = self.fragment_at(&p.dir)?;
        let links: Vec<(LinkId, LinkChoice)> = p.links.iter().map(|l| (l.id.clone(), l.choice.clone())).collect();
        promote::plan_promote(&self.ws, id, &p.parts, &p.options, &links, Some(self.lineage_file(&p.dir))).map_err(|e| self.localize_promote(e))
    }
}
