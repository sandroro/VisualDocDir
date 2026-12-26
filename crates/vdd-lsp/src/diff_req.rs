//! Requests of the comparison between two Git states (COL-004).
//!
//! dd:urn:uuid:6e55f345-6317-4223-acd1-3498618469a7?rel=implement

use std::path::PathBuf;

use serde::Deserialize;
use vdd_core::b64;
use vdd_core::doc_diff::{self, DiffOptions, DocDiff, Range, Refs};

use crate::state::State;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    /// The document or element `dir` with its subelements.
    Dir,
    /// All documents of the workspace folder `dir` is in.
    All,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocDiffParams {
    pub dir: PathBuf,
    pub scope: Scope,
    pub range: Range,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefsParams {
    pub dir: PathBuf,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectParams {
    pub dir: PathBuf,
    /// None: the working tree.
    pub commit: Option<String>,
    /// File relative to the repository.
    pub path: String,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectData {
    pub mime: &'static str,
    /// Base64.
    pub data: String,
}

impl State {
    /// Documents compared between two Git states (COL-004).
    pub fn doc_diff(&self, p: &DocDiffParams) -> Result<DocDiff, String> {
        let path = match p.scope {
            Scope::Dir => &p.dir,
            Scope::All => {
                let key = vdd_core::path_key(&p.dir);
                let holds = |f: &&PathBuf| key.starts_with(&format!("{}/", vdd_core::path_key(f)));
                // The innermost folder; the document itself if it was opened alone.
                self.folders.iter().filter(holds).max_by_key(|f| f.as_os_str().len()).unwrap_or(&p.dir)
            }
        };
        let opts = DiffOptions { overlay: self.open.clone(), ..Default::default() };
        doc_diff::diff(std::slice::from_ref(path), &p.range, Some(&self.ws), &opts).map_err(|e| self.localize_diff(e))
    }

    /// Tags, branches and commits to choose from.
    pub fn git_refs(&self, p: &RefsParams) -> Result<Refs, String> {
        doc_diff::refs(&p.dir).map_err(|e| self.localize_diff(e))
    }

    /// Picture of an element in one of the compared states.
    pub fn diff_object(&self, p: &ObjectParams) -> Result<ObjectData, String> {
        let data = doc_diff::object_at(&p.dir, p.commit.as_deref(), &p.path).map_err(|e| self.localize_diff(e))?;
        let ext = p.path.rsplit('.').next().unwrap_or_default();
        let mime = vdd_core::objects::OBJECT_TYPES.iter().find(|o| o.ext == ext).map_or("application/octet-stream", |o| o.mime);
        Ok(ObjectData { mime, data: b64::encode(&data) })
    }

    fn localize_diff(&self, e: String) -> String {
        if !self.de() {
            return e;
        }
        // The hint about shallow clones follows any message.
        if let Some((a, b)) = e.split_once(" – this is a shallow clone") {
            let command = b.rsplit(": ").next().unwrap_or_default();
            return format!("{} – der Klon ist flach (git clone --depth). Die Historie holt: {command}", self.localize_diff(a.to_string()));
        }
        const PREFIXES: [(&str, &str); 8] = [
            ("unknown revision: ", "Unbekannter Git-Stand: "),
            ("invalid revision: ", "Ungültiger Git-Stand: "),
            ("invalid date: ", "Ungültiges Datum: "),
            ("not an object file: ", "Kein Bild oder Diagramm: "),
            ("no commit up to ", "Kein Commit bis zum "),
            ("no commit before ", "Kein Commit vor dem "),
            ("not in a Git repository: ", "Nicht in einem Git-Repository: "),
            ("no DocDir document in either state: ", "In keinem der beiden Stände gibt es ein DocDir-Dokument: "),
        ];
        if let Some((en, de)) = PREFIXES.iter().find(|(en, _)| e.starts_with(en)) {
            return format!("{de}{}", &e[en.len()..]).replace(" or DD.MM.YYYY", " oder TT.MM.JJJJ").replace("(YYYY-MM-DD", "(JJJJ-MM-TT");
        }
        if let Some(names) = e.strip_prefix("no common base of ") {
            return format!("Keine gemeinsame Basis von {}", names.replacen(" and ", " und ", 1));
        }
        match e.as_str() {
            "the working tree can only be the newer state" => "Der Arbeitsstand kann nur der neuere Stand sein".into(),
            "the documents are in different Git repositories" => "Die Dokumente liegen in verschiedenen Git-Repositories".into(),
            _ => e,
        }
    }
}
