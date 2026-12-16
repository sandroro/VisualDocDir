//! Source editor of the standalone app (PLT-007): fragment files
//! (`text.md`, `meta.yaml`, `relations.list`, `object.*` sources) and other
//! text files of the workspace (source code with DocDir links) with the
//! language server's features – display names behind links (inlay hints),
//! completion, diagnostics, hover and go to definition – computed by the
//! same `State` as in VS Code, on the unsaved text of the page.
//!
//! dd:urn:uuid:8f3cd720-6d3d-4579-98a5-d3ea979962b4?rel=implement

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use vdd_lsp::lsp_types as lsp;

use crate::host::{edit_url, Host};

/// Largest file the source editor opens.
const MAX_SIZE: u64 = 4 * 1024 * 1024;

/// Language of a file for highlighting.
pub fn language(path: &Path) -> &'static str {
    let name = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    match (name.as_str(), ext.as_str()) {
        ("relations.list" | "class.list", _) => "list",
        (_, "md" | "markdown") => "markdown",
        (_, "yaml" | "yml") => "yaml",
        (_, "json") => "json",
        (_, "plantuml" | "puml" | "pu" | "iuml") => "plantuml",
        (_, "dot" | "gv") => "dot",
        (_, "xml" | "html" | "xhtml" | "svg" | "rnc") => "xml",
        (_, "sh" | "py" | "nix" | "toml" | "do" | "rb" | "pl" | "r" | "ps1") => "hash",
        (_, "rs" | "ts" | "tsx" | "js" | "mjs" | "cjs" | "jsx" | "c" | "h" | "cpp" | "hpp" | "cc" | "cs" | "java" | "kt" | "go" | "swift" | "scala" | "dart") => "code",
        _ => "text",
    }
}

/// Whether a file is shown as text (not an image or archive).
pub fn is_text(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else { return false };
    if !meta.is_file() || meta.len() > MAX_SIZE {
        return false;
    }
    fs::read(path).is_ok_and(|b| !b.contains(&0) && std::str::from_utf8(&b).is_ok())
}

fn pos(v: &Value) -> lsp::Position {
    lsp::Position::new(v["line"].as_u64().unwrap_or(0) as u32, v["character"].as_u64().unwrap_or(0) as u32)
}

fn range(r: &lsp::Range) -> Value {
    json!({ "start": { "line": r.start.line, "character": r.start.character }, "end": { "line": r.end.line, "character": r.end.character } })
}

fn hover_text(h: &lsp::Hover) -> String {
    match &h.contents {
        lsp::HoverContents::Markup(m) => m.value.clone(),
        lsp::HoverContents::Scalar(s) => marked(s),
        lsp::HoverContents::Array(a) => a.iter().map(marked).collect::<Vec<_>>().join("\n\n"),
    }
}

fn marked(s: &lsp::MarkedString) -> String {
    match s {
        lsp::MarkedString::String(s) => s.clone(),
        lsp::MarkedString::LanguageString(l) => l.value.clone(),
    }
}

impl Host {
    /// Text files of the fragment containing `path` (tabs of the editor).
    fn siblings(&self, path: &Path) -> Vec<String> {
        let Some(dir) = path.parent() else { return Vec::new() };
        if !dir.join("name.txt").is_file() {
            return Vec::new();
        }
        let mut out: Vec<String> = fs::read_dir(dir)
            .map(|d| d.flatten().filter(|e| is_text(&e.path())).map(|e| e.file_name().to_string_lossy().to_string()).collect())
            .unwrap_or_default();
        // Content first, then meta data and relations, the identity last.
        let rank = |n: &str| match n {
            n if n.starts_with("text.") || n == "reference.txt" => 0,
            n if n.starts_with("object.") => 1,
            n if n.starts_with("meta.") => 2,
            "relations.list" | "relations.json" => 3,
            "name.txt" => 9,
            _ => 5,
        };
        out.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.cmp(b)));
        out
    }

    /// Diagnostics and inlay hints of `path` (open buffer or disk).
    fn analysis(&mut self, path: &Path) -> Value {
        let uri = lsp::Url::from_file_path(path).ok();
        let mut diagnostics = Vec::new();
        for p in self.state.diagnostics() {
            if Some(&p.uri) != uri.as_ref() {
                continue;
            }
            for d in p.diagnostics {
                let severity = match d.severity {
                    Some(lsp::DiagnosticSeverity::ERROR) => "error",
                    Some(lsp::DiagnosticSeverity::WARNING) => "warning",
                    _ => "info",
                };
                diagnostics.push(json!({ "range": range(&d.range), "severity": severity, "message": d.message, "source": d.source }));
            }
        }
        let hints: Vec<Value> = self
            .state
            .inlay_hints(path)
            .into_iter()
            .map(|h| {
                let label = match h.label {
                    lsp::InlayHintLabel::String(s) => s,
                    lsp::InlayHintLabel::LabelParts(p) => p.into_iter().map(|x| x.value).collect(),
                };
                json!({ "line": h.position.line, "character": h.position.character, "label": label.trim() })
            })
            .collect();
        json!({ "diagnostics": diagnostics, "hints": hints })
    }

    /// Requests of the source editor page (`/src`).
    pub fn source_request(&mut self, req: &Value) -> Result<Value, String> {
        let de = self.settings.lang().starts_with("de");
        let path = PathBuf::from(req["path"].as_str().unwrap_or(""));
        if !self.inside(&path) {
            return Err(if de { "Außerhalb des Arbeitsbereichs".into() } else { "Outside the workspace".into() });
        }
        let text = req["text"].as_str().map(|t| t.to_string());
        let op = req["op"].as_str().unwrap_or("");
        // Requests on unsaved text work on the page's buffer.
        if let (Some(t), true) = (&text, ["analyze", "complete", "hover", "definition"].contains(&op)) {
            self.state.open_document(path.clone(), t.clone());
        }
        match op {
            "load" => {
                if !is_text(&path) {
                    return Err(if de { "Keine Textdatei (oder größer als 4 MB)".into() } else { "Not a text file (or larger than 4 MB)".into() });
                }
                let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
                let crlf = text.contains("\r\n");
                let doc = self.state.document(&path);
                let fragment = path.parent().filter(|d| d.join("name.txt").is_file()).map(Path::to_path_buf);
                let imported = doc.as_ref().and_then(|m| m.fragments.first().map(|f| f.imported)).unwrap_or(false);
                let mut v = json!({
                    "text": text.replace("\r\n", "\n"),
                    "crlf": crlf,
                    "lang": language(&path),
                    "file": path.file_name().map(|n| n.to_string_lossy().to_string()),
                    "dir": path.parent(),
                    "siblings": self.siblings(&path),
                    "readOnly": imported,
                    "visual": match (&doc, &fragment) {
                        (Some(m), Some(f)) => json!(edit_url(&m.dir, Some(f))),
                        _ => Value::Null,
                    },
                    "document": doc.as_ref().map(|m| m.name.clone()),
                });
                v["analysis"] = self.analysis(&path);
                Ok(v)
            }
            "analyze" => Ok(self.analysis(&path)),
            "save" => {
                let Some(t) = text else { return Err("text".into()) };
                if self.state.document(&path).and_then(|m| m.fragments.first().map(|f| f.imported)).unwrap_or(false) {
                    return Err(if de { "Importierte Inhalte sind schreibgeschützt.".into() } else { "Imported content is read only.".into() });
                }
                // Fragment files: UTF-8 with LF (DocDir runs on Linux, NFR-004);
                // other files keep their line endings.
                let in_fragment = path.parent().is_some_and(|d| d.join("name.txt").is_file());
                let t = if !in_fragment && req["crlf"].as_bool() == Some(true) { t.replace('\n', "\r\n") } else { t };
                fs::write(&path, &t).map_err(|e| e.to_string())?;
                self.state.close_document(&path);
                self.state.files_changed(&[(path.clone(), true)]);
                Ok(self.analysis(&path))
            }
            "close" => {
                self.state.close_document(&path);
                Ok(Value::Null)
            }
            "complete" => {
                let items = match self.state.completion(&path, pos(req)) {
                    Some(lsp::CompletionResponse::Array(a)) => a,
                    Some(lsp::CompletionResponse::List(l)) => l.items,
                    None => Vec::new(),
                };
                let items: Vec<Value> = items
                    .into_iter()
                    .take(200)
                    .map(|i| {
                        let edit = match &i.text_edit {
                            Some(lsp::CompletionTextEdit::Edit(e)) => json!({ "range": range(&e.range), "newText": e.new_text }),
                            Some(lsp::CompletionTextEdit::InsertAndReplace(e)) => json!({ "range": range(&e.replace), "newText": e.new_text }),
                            None => Value::Null,
                        };
                        json!({ "label": i.label, "detail": i.detail, "insertText": i.insert_text, "filterText": i.filter_text, "snippet": i.insert_text_format == Some(lsp::InsertTextFormat::SNIPPET), "edit": edit })
                    })
                    .collect();
                Ok(json!(items))
            }
            "hover" => Ok(json!(self.state.hover(&path, pos(req)).map(|h| hover_text(&h)))),
            "definition" => {
                let Some(loc) = self.state.definition(&path, pos(req)) else { return Ok(Value::Null) };
                let Ok(target) = loc.uri.to_file_path() else { return Ok(Value::Null) };
                let dir = if target.is_dir() { target.clone() } else { target.parent().map(Path::to_path_buf).unwrap_or_default() };
                let visual = self.state.document(&dir).map(|m| edit_url(&m.dir, Some(&dir)));
                let source = if target.is_file() && is_text(&target) { Some(source_url(&target, Some(loc.range.start.line))) } else { None };
                Ok(json!({ "visual": visual, "source": source, "path": target }))
            }
            _ => Err(format!("unknown op {op}")),
        }
    }
}

/// URL of the source editor of a file, optionally at a line (zero-based).
pub fn source_url(path: &Path, line: Option<u32>) -> String {
    let mut u = format!("/source?path={}", crate::server::url_encode(&path.to_string_lossy()));
    if let Some(l) = line {
        u.push_str(&format!("&line={l}"));
    }
    u
}
