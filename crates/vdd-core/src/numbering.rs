//! Numbering of sections, figures and tables of an article, following the
//! DocDir index (`DD/40_RndDoc/Idx`): qualified sections (sections whose
//! parent is the article or a qualified section) are numbered hierarchically,
//! preliminary sections (`class.list` with `prelim`) are not; figures and
//! tables with caption are counted per article.

use std::collections::HashMap;

use serde::Serialize;

use crate::model::{Content, FragmentId};
use crate::naming::{element_kind, ElementKind};
use crate::workspace::Workspace;

/// Label of a numbered element.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "number", rename_all = "kebab-case")]
pub enum Number {
    /// Section number, e.g. `3.2`.
    Section(String),
    /// Unnumbered preliminary section.
    Prelim,
    Figure(u32),
    Table(u32),
}

impl Number {
    /// Label as DocDir prints it in automatic link labels.
    pub fn label(&self, lang: &str) -> String {
        let de = lang.starts_with("de");
        match self {
            Number::Section(n) => format!("§ {n}"),
            Number::Prelim => String::new(),
            Number::Figure(n) => format!("{} {n}", if de { "Abbildung" } else { "Figure" }),
            Number::Table(n) => format!("{} {n}", if de { "Tabelle" } else { "Table" }),
        }
    }
}

/// Numbers of all numbered fragments of the article `article`.
pub fn number_article(ws: &Workspace, article: FragmentId) -> HashMap<FragmentId, Number> {
    let mut out = HashMap::new();
    let mut figures = 0;
    let mut tables = 0;
    number_children(ws, article, "", &mut out, &mut figures, &mut tables, true);
    out
}

fn has_caption(ws: &Workspace, id: FragmentId) -> bool {
    let f = ws.get(id);
    let t = f.text.as_deref().unwrap_or("");
    match f.content {
        Content::Html => t.contains("<caption"),
        Content::Csv => t.lines().any(|l| l.split(',').all(|c| c.trim().is_empty())),
        Content::Markdown => t.lines().any(|l| l.trim_start().starts_with("Table:") || l.trim_start().starts_with(": ")),
        _ => false,
    }
}

fn number_children(
    ws: &Workspace,
    parent: FragmentId,
    prefix: &str,
    out: &mut HashMap<FragmentId, Number>,
    figures: &mut u32,
    tables: &mut u32,
    qualified_parent: bool,
) {
    let mut section = 0;
    for &c in &ws.get(parent).children {
        let f = ws.get(c);
        if f.is_article() {
            continue; // nested documents number themselves
        }
        let kind = element_kind(f);
        let mut child_prefix = prefix.to_string();
        let mut qualified = false;
        match kind {
            ElementKind::Section if f.classes.iter().any(|c| c == "prelim") => {
                out.insert(c, Number::Prelim);
            }
            ElementKind::Section if qualified_parent => {
                section += 1;
                child_prefix = if prefix.is_empty() { section.to_string() } else { format!("{prefix}.{section}") };
                out.insert(c, Number::Section(child_prefix.clone()));
                qualified = true;
            }
            ElementKind::Figure => {
                *figures += 1;
                out.insert(c, Number::Figure(*figures));
            }
            ElementKind::Table if has_caption(ws, c) => {
                *tables += 1;
                out.insert(c, Number::Table(*tables));
            }
            _ => {}
        }
        number_children(ws, c, &child_prefix, out, figures, tables, qualified);
    }
}
