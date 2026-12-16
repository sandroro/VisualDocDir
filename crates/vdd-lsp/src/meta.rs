//! Completion and hover in `meta.yaml` based on the meta schemas (SCH-004).

use std::path::Path;

use lsp_types as lsp;
use vdd_core::schema::FieldDef;

use crate::state::{escape_md, markdown_hover, pos, utf16_len, utf16_to_byte, State};

impl State {
    /// Keys at line start, enumeration values after `key:`.
    pub(crate) fn meta_completion(&self, path: &Path, position: lsp::Position) -> Option<lsp::CompletionResponse> {
        let text = self.file_text(path).unwrap_or_default();
        let line = text.split('\n').nth(position.line as usize).unwrap_or("");
        let cursor = utf16_to_byte(line, position.character);
        let before = &line[..cursor];
        let indent = before.len() - before.trim_start().len();
        if indent > 0 {
            return None; // nested structures (e.g. kdm:signature entries)
        }

        let items = match before.find(": ").or_else(|| before.strip_suffix(':').map(|b| b.len())) {
            // Value position.
            Some(colon) => {
                let key = before[..colon].trim();
                let def = self.schema.fields.get(key)?;
                let value_start = before[colon + 1..].len() - before[colon + 1..].trim_start().len() + colon + 1;
                let range = lsp::Range::new(pos(position.line, utf16_len(&line[..value_start])), position);
                let prefix = if before.ends_with(':') { " " } else { "" };
                def.values
                    .iter()
                    .map(|v| lsp::CompletionItem {
                        label: v.clone(),
                        kind: Some(lsp::CompletionItemKind::ENUM_MEMBER),
                        text_edit: Some(lsp::CompletionTextEdit::Edit(lsp::TextEdit {
                            range,
                            new_text: format!("{prefix}{v}"),
                        })),
                        ..Default::default()
                    })
                    .collect()
            }
            // Key position.
            None => {
                let present: Vec<&str> = text.lines().filter_map(|l| meta_key_of_line(l).map(|(k, _)| k)).collect();
                let range = lsp::Range::new(pos(position.line, 0), position);
                self.schema
                    .fields
                    .values()
                    .filter(|d| !present.contains(&d.key.as_str()))
                    .map(|d| {
                        let (new_text, format) = if d.values.is_empty() {
                            (format!("{}: ", d.key), lsp::InsertTextFormat::PLAIN_TEXT)
                        } else {
                            (format!("{}: ${{1|{}|}}", d.key, d.values.join(",")), lsp::InsertTextFormat::SNIPPET)
                        };
                        lsp::CompletionItem {
                            label: d.key.clone(),
                            kind: Some(lsp::CompletionItemKind::FIELD),
                            detail: Some(field_detail(d, self.de())),
                            insert_text_format: Some(format),
                            text_edit: Some(lsp::CompletionTextEdit::Edit(lsp::TextEdit { range, new_text })),
                            ..Default::default()
                        }
                    })
                    .collect()
            }
        };
        Some(lsp::CompletionResponse::Array(items))
    }

    /// Description of the field under the cursor.
    pub(crate) fn meta_hover(&self, path: &Path, position: lsp::Position) -> Option<lsp::Hover> {
        let text = self.file_text(path)?;
        let line = text.split('\n').nth(position.line as usize)?;
        let (key, _) = meta_key_of_line(line)?;
        let def = self.schema.fields.get(key)?;
        let mut s = format!("**{}**\n\n{}", escape_md(key), escape_md(&field_detail(def, self.de())));
        let source = def.source.rsplit(['/', '\\']).next().unwrap_or(&def.source);
        s.push_str(&format!("\n\n_Schema: {}_", escape_md(source)));
        Some(markdown_hover(s, None))
    }
}

/// Key of a top-level `key: value` line and the byte offset where the value
/// starts. Keys may contain `:` themselves (`req:status: draft`).
pub(crate) fn meta_key_of_line(line: &str) -> Option<(&str, usize)> {
    if line.starts_with([' ', '\t', '-', '#']) {
        return None;
    }
    let (key, after) = match line.find(": ") {
        Some(i) => (&line[..i], i + 1),
        None => (line.trim_end().strip_suffix(':')?, line.trim_end().len()),
    };
    let value_start = after + (line[after..].len() - line[after..].trim_start().len());
    Some((key.trim().trim_matches('"'), value_start))
}

/// Short description of a field: values, pattern, multiplicity.
fn field_detail(d: &FieldDef, de: bool) -> String {
    let mut parts = Vec::new();
    if !d.values.is_empty() {
        parts.push(d.values.join(" | "));
    } else if let Some(p) = &d.pattern {
        parts.push(format!("{} {p}", if de { "Muster" } else { "pattern" }));
    } else if d.complex {
        parts.push(if de { "strukturiert" } else { "structured" }.to_string());
    } else {
        parts.push("Text".to_string());
    }
    if d.multiple {
        parts.push(if de { "mehrfach (Liste)" } else { "multiple (list)" }.to_string());
    }
    parts.join(" · ")
}
