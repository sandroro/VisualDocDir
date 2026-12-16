//! Extraction of DocDir links from fragment files.

use std::sync::OnceLock;

use regex::Regex;
use serde::Serialize;

use crate::uri::DdUri;

/// A position in a text file. `line` is 0-based; `col_utf16` counts UTF-16
/// code units (as LSP does by default), `byte` is the offset in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Pos {
    pub line: u32,
    pub col_utf16: u32,
    pub byte: usize,
}

/// One occurrence of a DocDir link in a file of a fragment.
#[derive(Debug, Clone, Serialize)]
pub struct LinkOcc {
    pub uri: DdUri,
    /// The link as written in the file.
    pub raw: String,
    /// File name inside the fragment directory, e.g. `text.md`.
    pub file: String,
    pub start: Pos,
    pub end: Pos,
    /// For Markdown reference definitions (`[Label]: dd:…`) the label.
    pub label: Option<String>,
}

fn link_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?:docdir:///|dd[:/])urn:[^\s()\[\]<>"'`]+"#).expect("valid regex")
    })
}

fn ref_def_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^ {0,3}\[([^\]]+)\]:\s*").expect("valid regex"))
}

fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// Whether the given file kind is Markdown (code spans and fences are skipped).
fn is_markdown(file: &str) -> bool {
    file.ends_with(".md")
}

/// Extracts all DocDir links from `content` of the fragment file `file`.
///
/// For Markdown, links inside fenced code blocks and inline code spans are
/// ignored, since Pandoc does not treat them as links either.
pub fn extract(file: &str, content: &str) -> Vec<LinkOcc> {
    let markdown = is_markdown(file);
    let mut out = Vec::new();
    let mut fence: Option<String> = None;
    let mut line_start = 0usize;

    for (line_no, line) in content.split('\n').enumerate() {
        let this_start = line_start;
        line_start += line.len() + 1;

        if markdown {
            let trimmed = line.trim_start();
            let marker: String = trimmed
                .chars()
                .take_while(|c| *c == '`' || *c == '~')
                .collect();
            if let Some(open) = &fence {
                if marker.len() >= open.len() && marker.starts_with(&open[..1]) {
                    fence = None;
                }
                continue;
            }
            if marker.len() >= 3 && (marker.chars().all(|c| c == '`') || marker.chars().all(|c| c == '~')) {
                fence = Some(marker);
                continue;
            }
        }

        let code_spans = if markdown { code_span_ranges(line) } else { Vec::new() };
        let label = if markdown {
            ref_def_regex()
                .captures(line)
                .map(|c| (c.get(0).unwrap().end(), c[1].to_string()))
        } else {
            None
        };

        for m in link_regex().find_iter(line) {
            if code_spans.iter().any(|(s, e)| m.start() >= *s && m.start() < *e) {
                continue;
            }
            // Trailing sentence punctuation is not part of the link.
            let raw = m.as_str().trim_end_matches(['.', ',', ';', ':', '!']);
            let Some(uri) = DdUri::parse(raw) else { continue };
            let start_col = utf16_len(&line[..m.start()]);
            let def_label = label
                .as_ref()
                .filter(|(end, _)| *end == m.start())
                .map(|(_, l)| l.clone());
            out.push(LinkOcc {
                uri,
                raw: raw.to_string(),
                file: file.to_string(),
                start: Pos {
                    line: line_no as u32,
                    col_utf16: start_col,
                    byte: this_start + m.start(),
                },
                end: Pos {
                    line: line_no as u32,
                    col_utf16: start_col + utf16_len(raw),
                    byte: this_start + m.start() + raw.len(),
                },
                label: def_label,
            });
        }
    }
    out
}

/// Byte ranges of inline code spans (`` `…` ``) in one line.
fn code_span_ranges(line: &str) -> Vec<(usize, usize)> {
    let bytes = line.as_bytes();
    let mut ranges = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let mut n = 0;
            while i + n < bytes.len() && bytes[i + n] == b'`' {
                n += 1;
            }
            let open_end = i + n;
            let delim = &line[i..open_end];
            if let Some(rel) = line[open_end..].find(delim) {
                let close = open_end + rel + n;
                ranges.push((i, close));
                i = close;
                continue;
            }
            i = open_end;
        } else {
            i += 1;
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_reference_definitions_with_label() {
        let md = "See [][DD].\n\n[DD]: dd:urn:uuid:511cd3b1-52a0-42bc-8b1a-2954a5ecfd37?rel=apply\n";
        let links = extract("text.md", md);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].label.as_deref(), Some("DD"));
        assert_eq!(links[0].start.line, 2);
        assert_eq!(links[0].start.col_utf16, 6);
        assert_eq!(links[0].uri.rel(), Some("apply"));
    }

    #[test]
    fn finds_inline_links_and_strips_punctuation() {
        let md = "Ä [x](dd:urn:uuid:a-b) and docdir:///urn:x/item.\n";
        let links = extract("text.md", md);
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].raw, "dd:urn:uuid:a-b");
        assert_eq!(links[0].start.col_utf16, 6);
        assert_eq!(links[0].start.byte, "Ä [x](".len());
        assert_eq!(links[1].raw, "docdir:///urn:x/item");
    }

    #[test]
    fn skips_code() {
        let md = "```\ndd:urn:some-where/fragment\n```\n`dd:urn:a` dd:urn:b\n";
        let links = extract("text.md", md);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].uri.urn, "urn:b");
    }

    #[test]
    fn html_is_scanned_completely() {
        let html = "<a href=\"dd:urn:uuid:x\">x</a>";
        assert_eq!(extract("text.txt", html).len(), 1);
    }
}
