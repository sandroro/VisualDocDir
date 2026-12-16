//! DocDir links in source code comments (TRC-006): index, hover, inlay
//! names, go to definition, completion, diagnostics and backlinks.
//!
//! dd:urn:uuid:45809673-dc72-43b6-a0ba-791033bf8438?rel=implement

use std::collections::HashMap;
use std::path::Path;

use lsp_types::{self as lsp, Url};
use vdd_core::code_links::{self, CodeLink, CodeRef};
use vdd_core::{naming, path_key};

use crate::state::{escape_md, markdown_hover, pos, utf16_to_byte, State};

fn range_of(c: &CodeLink) -> lsp::Range {
    lsp::Range::new(pos(c.link.start.line, c.link.start.col_utf16), pos(c.link.end.line, c.link.end.col_utf16))
}

impl State {
    /// Whether `path` is a source file whose comments are searched for links.
    pub fn is_code_path(&self, path: &Path) -> bool {
        self.code.enabled && code_links::is_code_file(path, &self.code.extensions) && self.ws.fragment_of_file(path).is_none()
    }

    /// Searches all workspace folders (initially and after configuration changes).
    pub fn rescan_code(&mut self) {
        self.code.links.clear();
        if !self.code.enabled {
            return;
        }
        for f in self.folders.clone() {
            for c in code_links::scan(&f, &self.code.extensions) {
                self.code.links.entry(path_key(&c.path)).or_default().push(c);
            }
        }
    }

    /// A source file was opened, changed, saved or deleted (`text` None: read from disk).
    pub fn update_code_file(&mut self, path: &Path, text: Option<String>) {
        let key = path_key(path);
        let text = text.or_else(|| std::fs::read_to_string(path).ok());
        match text {
            Some(t) if t.contains("urn:") => {
                self.code.links.insert(key, code_links::code_links_in(path, &t));
            }
            _ => {
                self.code.links.remove(&key);
            }
        }
    }

    fn code_link_at(&self, path: &Path, position: lsp::Position) -> Option<&CodeLink> {
        self.code.links.get(&path_key(path))?.iter().find(|c| {
            c.link.start.line == position.line && c.link.start.col_utf16 <= position.character && position.character <= c.link.end.col_utf16
        })
    }

    pub fn code_hover(&self, path: &Path, position: lsp::Position) -> Option<lsp::Hover> {
        let c = self.code_link_at(path, position)?;
        let value = match self.ws.resolve(&c.link.uri) {
            Some(t) => self.describe(t, None, c.link.uri.rel()),
            None => format!("⚠ {} `{}`", if self.de() { "Ziel nicht gefunden:" } else { "Target not found:" }, escape_md(&c.link.uri.urn)),
        };
        Some(markdown_hover(value, Some(range_of(c))))
    }

    pub fn code_definition(&self, path: &Path, position: lsp::Position) -> Option<lsp::Location> {
        let c = self.code_link_at(path, position)?;
        self.fragment_location(self.ws.resolve(&c.link.uri)?)
    }

    /// Speaking name after each link in a comment (like in fragment files, REF-001).
    pub fn code_inlay_hints(&self, path: &Path) -> Vec<lsp::InlayHint> {
        let Some(links) = self.code.links.get(&path_key(path)) else { return Vec::new() };
        links
            .iter()
            .filter_map(|c| {
                let t = self.ws.resolve(&c.link.uri)?;
                Some(lsp::InlayHint {
                    position: pos(c.link.end.line, c.link.end.col_utf16),
                    label: lsp::InlayHintLabel::String(format!("▸ {}", naming::qualified_name(&self.ws, t, None))),
                    kind: None,
                    text_edits: None,
                    tooltip: Some(lsp::InlayHintTooltip::MarkupContent(lsp::MarkupContent {
                        kind: lsp::MarkupKind::Markdown,
                        value: self.describe(t, None, c.link.uri.rel()),
                    })),
                    padding_left: Some(true),
                    padding_right: None,
                    data: None,
                })
            })
            .collect()
    }

    /// Completion of `dd:` links in comments; inserts the URN and `?rel=implement`.
    pub fn code_completion(&self, path: &Path, position: lsp::Position) -> Option<lsp::CompletionResponse> {
        let text = self.file_text(path)?;
        let line = text.split('\n').nth(position.line as usize).unwrap_or("");
        let cursor = utf16_to_byte(line, position.character);
        let before = &line[..cursor];
        let start = before.rfind(|c: char| c.is_whitespace() || "([<\"'`".contains(c)).map(|i| i + 1).unwrap_or(0);
        let token = &before[start..];
        if !(token.starts_with("dd:") || token == "dd") || !code_links::in_comment(line, start) {
            return None;
        }
        let range = lsp::Range::new(pos(position.line, line[..start].encode_utf16().count() as u32), position);
        let items = self
            .ws
            .fragments
            .iter()
            .filter(|f| f.urn.is_some() && !self.ws.is_external(f.id))
            .map(|f| {
                let urn = f.urn.as_deref().unwrap_or_default();
                let name = naming::qualified_name(&self.ws, f.id, None);
                let alias_path = self.ws.alias_path(f.id);
                lsp::CompletionItem {
                    label: name.clone(),
                    kind: Some(lsp::CompletionItemKind::REFERENCE),
                    detail: Some(alias_path.clone()),
                    documentation: Some(lsp::Documentation::MarkupContent(lsp::MarkupContent {
                        kind: lsp::MarkupKind::Markdown,
                        value: self.describe(f.id, None, None),
                    })),
                    filter_text: Some(format!("dd:{name} {alias_path} {urn}")),
                    sort_text: Some(alias_path),
                    insert_text_format: Some(lsp::InsertTextFormat::SNIPPET),
                    text_edit: Some(lsp::CompletionTextEdit::Edit(lsp::TextEdit { range, new_text: format!("dd:{urn}?rel=${{1:implement}}") })),
                    // Content file of the target, for previews in link searches.
                    data: f
                        .content_file
                        .as_ref()
                        .and_then(|c| Url::from_file_path(f.dir.join(c)).ok())
                        .map(|u| serde_json::json!({ "file": u.as_str() })),
                    ..Default::default()
                }
            })
            .collect();
        Some(lsp::CompletionResponse::List(lsp::CompletionList { is_incomplete: false, items }))
    }

    /// Code locations whose links point to `urn` (backlinks, REF-006).
    pub fn code_refs(&self, urn: &str) -> Vec<CodeRef> {
        let mut out: Vec<CodeRef> = self
            .code
            .links
            .values()
            .flatten()
            .filter(|c| c.link.uri.urn == urn)
            .map(|c| CodeRef { path: c.path.clone(), line: c.link.start.line, rel: c.link.uri.rel().map(str::to_string), text: c.line_text.clone() })
            .collect();
        out.sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));
        out
    }

    pub fn code_locations(&self, urn: &str) -> Vec<lsp::Location> {
        self.code
            .links
            .values()
            .flatten()
            .filter(|c| c.link.uri.urn == urn)
            .filter_map(|c| Some(lsp::Location::new(Url::from_file_path(&c.path).ok()?, range_of(c))))
            .collect()
    }

    /// Warnings for well-formed links in comments whose target does not exist.
    pub fn code_diagnostics(&self, by_file: &mut HashMap<Url, Vec<lsp::Diagnostic>>) {
        for c in self.code.links.values().flatten() {
            if self.ws.resolve(&c.link.uri).is_some() || !code_links::reportable(&c.link.uri.urn) || self.external_urns.contains(&c.link.uri.urn) {
                continue;
            }
            let Ok(uri) = Url::from_file_path(&c.path) else { continue };
            by_file.entry(uri).or_default().push(lsp::Diagnostic {
                range: range_of(c),
                severity: Some(lsp::DiagnosticSeverity::WARNING),
                code: Some(lsp::NumberOrString::String("code-link-unresolved".into())),
                source: Some("docdir".into()),
                message: if self.de() {
                    format!("DocDir-Link im Code: Ziel {} nicht gefunden", c.link.uri.urn)
                } else {
                    format!("DocDir link in code: target {} not found", c.link.uri.urn)
                },
                ..Default::default()
            });
        }
    }
}

/// Settings and index of code links.
#[derive(Debug)]
pub struct CodeIndex {
    pub enabled: bool,
    pub extensions: Vec<String>,
    /// Links per file (`path_key`).
    pub links: HashMap<String, Vec<CodeLink>>,
}

impl Default for CodeIndex {
    fn default() -> Self {
        CodeIndex { enabled: true, extensions: code_links::DEFAULT_EXTENSIONS.iter().map(|s| s.to_string()).collect(), links: HashMap::new() }
    }
}
