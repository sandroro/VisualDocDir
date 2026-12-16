//! Human readable names for fragments ("speaking names").
//!
//! Rule (see the requirements document, section "Lösungsansatz"):
//! 1. `shortText` meta field,
//! 2. first heading of the item,
//! 3. caption (`figcaption`, table `caption`, CSV caption),
//! 4. alias.
//!
//! Targets in another article are prefixed with that article's alias.

use std::sync::OnceLock;

use regex::Regex;

use crate::model::{Content, Fragment, FragmentId};
use crate::workspace::Workspace;

/// Separator between document alias and name.
pub const DOC_SEPARATOR: &str = " › ";

/// Kind of element a fragment represents in the rendered document
/// (used for tooltips and type filters, requirement REF-012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ElementKind {
    Document,
    Section,
    Text,
    Figure,
    Image,
    Diagram,
    Table,
    TableRow,
    ListItem,
    Reference,
    Generated,
    Unknown,
}

impl ElementKind {
    /// Label in the given UI language (`de` or anything else for English).
    pub fn label(self, lang: &str) -> &'static str {
        let de = lang.starts_with("de");
        match self {
            ElementKind::Document => if de { "Dokument" } else { "Document" },
            ElementKind::Section => if de { "Abschnitt" } else { "Section" },
            ElementKind::Text => "Text",
            ElementKind::Figure => if de { "Abbildung" } else { "Figure" },
            ElementKind::Image => if de { "Bild" } else { "Image" },
            ElementKind::Diagram => if de { "Diagramm" } else { "Diagram" },
            ElementKind::Table => if de { "Tabelle" } else { "Table" },
            ElementKind::TableRow => if de { "Tabellenzeile" } else { "Table row" },
            ElementKind::ListItem => if de { "Listenelement" } else { "List item" },
            ElementKind::Reference => if de { "Referenz" } else { "Reference" },
            ElementKind::Generated => if de { "Generiert" } else { "Generated" },
            ElementKind::Unknown => if de { "Unbekannt" } else { "Unknown" },
        }
    }
}

/// Determines the element kind of a fragment from type, content and text.
pub fn element_kind(f: &Fragment) -> ElementKind {
    match f.item_type.as_deref() {
        Some("article") => return ElementKind::Document,
        Some("figure") => return ElementKind::Figure,
        Some("li") => return ElementKind::ListItem,
        _ => {}
    }
    let text = f.text.as_deref().unwrap_or("");
    match &f.content {
        Content::Markdown | Content::Jira => {
            if markdown_heading(text).is_some() {
                ElementKind::Section
            } else {
                ElementKind::Text
            }
        }
        Content::Html => {
            if text.contains("<table") {
                ElementKind::Table
            } else {
                ElementKind::Text
            }
        }
        Content::Csv => ElementKind::Table,
        Content::CsvRow => ElementKind::TableRow,
        Content::ListItem => ElementKind::ListItem,
        Content::Reference => ElementKind::Reference,
        Content::Object { ext } => match ext.as_str() {
            "plantuml" | "ditaa" | "dot" | "pikchr" => ElementKind::Diagram,
            _ => ElementKind::Image,
        },
        Content::Generated => ElementKind::Generated,
        Content::Missing => ElementKind::Unknown,
    }
}

/// The speaking name of a fragment without document qualification.
pub fn display_name(f: &Fragment) -> String {
    if let Some(s) = f.meta_str("shortText").map(str::trim).filter(|s| !s.is_empty()) {
        return s.to_string();
    }
    if let Some(t) = &f.text {
        let name = match f.content {
            Content::Markdown | Content::ListItem => markdown_heading(t),
            Content::Html => html_caption(t),
            Content::Csv => csv_caption(t),
            _ => None,
        };
        if let Some(n) = name.filter(|n| !n.is_empty()) {
            return n;
        }
    }
    f.alias.clone()
}

/// The speaking name as seen from fragment `from`: qualified with the target's
/// article alias when the target lies in a different article.
pub fn qualified_name(ws: &Workspace, target: FragmentId, from: Option<FragmentId>) -> String {
    let name = display_name(ws.get(target));
    let target_article = ws.article_of(target);
    let from_article = from.and_then(|f| ws.article_of(f));
    match target_article {
        Some(a) if Some(a) != from_article && a != target => {
            format!("{}{}{}", ws.get(a).alias, DOC_SEPARATOR, name)
        }
        _ => name,
    }
}

/// Plain-text excerpt of the content, at most `max_chars` characters.
pub fn snippet(f: &Fragment, max_chars: usize) -> String {
    let Some(t) = &f.text else { return String::new() };
    let plain = tag_regex().replace_all(t, " ");
    let mut words = Vec::new();
    for line in plain.lines() {
        let line = line.trim();
        // Skip Markdown reference definitions; they carry no prose.
        if line.starts_with('[') && line.contains("]:") {
            continue;
        }
        words.extend(line.trim_start_matches('#').split_whitespace());
    }
    let joined = words.join(" ");
    if joined.chars().count() <= max_chars {
        joined
    } else {
        let mut s: String = joined.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

fn tag_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"<[^>]*>").expect("valid regex"))
}

/// The heading text if the Markdown item starts with an ATX heading.
fn markdown_heading(t: &str) -> Option<String> {
    let first = t.lines().map(str::trim).find(|l| !l.is_empty())?;
    let rest = first.strip_prefix('#')?;
    let rest = rest.trim_start_matches('#').trim();
    // Strip a trailing Pandoc attribute block `{#id .class}` and closing hashes.
    let rest = match rest.rfind('{') {
        Some(i) if rest.ends_with('}') => rest[..i].trim(),
        _ => rest,
    };
    Some(rest.trim_end_matches('#').trim().to_string())
}

fn html_caption(t: &str) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?is)<(figcaption|caption|h[1-6])[^>]*>(.*?)</(?:figcaption|caption|h[1-6])>").expect("valid regex")
    });
    let inner = re.captures(t)?.get(2)?.as_str();
    let text = tag_regex().replace_all(inner, "");
    Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// DocDir CSV tables carry an optional caption after an empty row.
fn csv_caption(t: &str) -> Option<String> {
    let lines: Vec<&str> = t.lines().collect();
    let empty = lines
        .iter()
        .position(|l| l.split(',').all(|c| c.trim().is_empty()))?;
    let caption_line = lines.get(empty + 1)?;
    Some(caption_line.split(',').next()?.trim().trim_matches('"').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading() {
        assert_eq!(markdown_heading("\n# Purpose and Scope {#p}\n\nx").as_deref(), Some("Purpose and Scope"));
        assert_eq!(markdown_heading("Plain text"), None);
    }

    #[test]
    fn captions() {
        assert_eq!(html_caption("<figcaption>Big <b>Img</b></figcaption>").as_deref(), Some("Big Img"));
        assert_eq!(csv_caption("H1,H2\nD1,D2\n,,\nCaption,,\n").as_deref(), Some("Caption"));
        assert_eq!(csv_caption("H1,H2\nD1,D2\n"), None);
    }
}
