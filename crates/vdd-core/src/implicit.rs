//! Implicit links via `shortName` (requirement REF-009).
//!
//! Mirrors DocDir's `prep1/1_auto-link-shortNames.xslt`: text is split into
//! words matching `\w[\w-]+`; a word equal to the `shortName` of another item
//! becomes a link (`?def=implicit`), except inside explicit links.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;

use crate::links::{LinkOcc, Pos};
use crate::model::{Content, Fragment};
use crate::uri::DdUri;

fn word_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\w[\w-]+").unwrap())
}

/// Source ranges that do not become text nodes outside of `<a>` elements:
/// explicit links, reference definitions and HTML tags.
fn masked_ranges(text: &str, markdown: bool) -> Vec<(usize, usize)> {
    static MD: OnceLock<Regex> = OnceLock::new();
    static HTML: OnceLock<Regex> = OnceLock::new();
    let html = HTML.get_or_init(|| Regex::new(r"(?is)<a\b.*?</a\s*>|<[^>]*>").unwrap());
    let md = MD.get_or_init(|| {
        Regex::new(r"(?m)^ {0,3}\[[^\]\n]+\]:.*$|\[[^\]\n]*\]\([^)\n]*\)|\[[^\]\n]*\]\[[^\]\n]*\]|<[a-z]+:[^>\s]*>").unwrap()
    });
    let mut out: Vec<(usize, usize)> = html.find_iter(text).map(|m| (m.start(), m.end())).collect();
    if markdown {
        out.extend(md.find_iter(text).map(|m| (m.start(), m.end())));
    }
    out
}

/// Implicit links in the content of `f`. `short_names` maps a `shortName` to
/// the URN of the (first) item defining it.
pub fn implicit_links(f: &Fragment, short_names: &HashMap<String, String>) -> Vec<LinkOcc> {
    if short_names.is_empty() {
        return Vec::new();
    }
    let (Some(text), Some(file)) = (&f.text, &f.content_file) else { return Vec::new() };
    let markdown = matches!(f.content, Content::Markdown | Content::ListItem);
    if !markdown && !matches!(f.content, Content::Html | Content::Csv | Content::CsvRow) {
        return Vec::new();
    }
    let masked = masked_ranges(text, markdown);
    let own = f.urn.as_deref();
    let mut out = Vec::new();
    // Line starts for positions.
    let line_starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
    let to_pos = |byte: usize| {
        let line = line_starts.partition_point(|s| *s <= byte) - 1;
        let col = text[line_starts[line]..byte].encode_utf16().count() as u32;
        Pos { line: line as u32, col_utf16: col, byte }
    };
    for m in word_regex().find_iter(text) {
        let Some(urn) = short_names.get(m.as_str()) else { continue };
        if Some(urn.as_str()) == own || masked.iter().any(|(s, e)| m.start() >= *s && m.start() < *e) {
            continue;
        }
        let raw = format!("docdir:///{urn}/fragment?def=implicit");
        let Some(uri) = DdUri::parse(&raw) else { continue };
        out.push(LinkOcc {
            uri,
            raw,
            file: file.clone(),
            start: to_pos(m.start()),
            end: to_pos(m.end()),
            label: Some(m.as_str().to_string()),
        });
    }
    out
}
