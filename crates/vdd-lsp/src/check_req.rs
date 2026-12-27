//! Overview of the problems of one or all documents (CHK-006): the same
//! checks as the diagnostics, for editors without a list of problems.
//!
//! dd:urn:uuid:2e6fd049-1f9c-4d4a-9e5e-46ccfdb6ca9d?rel=implement

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use vdd_core::{check, naming, Severity};

use crate::diff_req::Scope;
use crate::state::State;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckParams {
    pub dir: PathBuf,
    /// `dir`: its document; `all`: every document that is not imported.
    pub scope: Scope,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
    pub urn: Option<String>,
    /// Speaking name of the element.
    pub name: String,
    pub alias_path: String,
    /// Name of its document.
    pub document: String,
    pub dir: PathBuf,
    /// File name and line (from 1), if the problem has a place in a text.
    pub file: Option<String>,
    pub line: Option<u32>,
}

impl State {
    /// Problems in document order, errors of an element first.
    pub fn problems(&self, p: &CheckParams) -> Result<Vec<Problem>, String> {
        let id = self.ws.fragment_by_dir(&p.dir).ok_or("fragment not found")?;
        let article = self.ws.article_of(id);
        let mut list: Vec<_> = check(&self.ws, &self.check_options())
            .into_iter()
            .filter_map(|d| d.fragment.map(|f| (f, d)))
            .filter(|(f, _)| !self.ws.is_external(*f) && (p.scope == Scope::All || self.ws.article_of(*f) == article))
            .collect();
        let order: std::collections::HashMap<_, _> = self.ws.root_fragments.iter().flat_map(|r| self.ws.walk(*r)).enumerate().map(|(i, f)| (f, i)).collect();
        list.sort_by_key(|(f, d)| (order.get(f).copied(), d.severity, d.range.map(|r| r.0.line)));
        Ok(list
            .into_iter()
            .map(|(f, d)| {
                let fragment = self.ws.get(f);
                Problem {
                    severity: d.severity,
                    code: d.code,
                    urn: fragment.urn.clone(),
                    name: naming::display_name(fragment),
                    alias_path: self.ws.alias_path(f),
                    document: self.ws.article_of(f).map(|a| naming::display_name(self.ws.get(a))).unwrap_or_default(),
                    dir: fragment.dir.clone(),
                    file: d.range.and(d.path.file_name()).map(|n| n.to_string_lossy().into_owned()),
                    line: d.range.map(|r| r.0.line + 1),
                    message: d.message,
                }
            })
            .collect())
    }
}
