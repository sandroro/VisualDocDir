//! Naming style of directory names (aliases): DocDir short forms (`Ppln`,
//! `Ovrvw`, `AbbrvtnTbl`) or full words (`ErsteSchritte`). DocDir itself
//! only prescribes the syntax (sort prefix `NN_`, `!`, `alias.txt`); its own
//! documents use short forms, and so does VisualDocDir's project. New
//! fragments follow the style of their document; deviating names are
//! reported and can be converted (STR-013).
//!
//! dd:urn:uuid:1572414f-a925-4897-b314-8fe674d97fce?rel=implement

use std::collections::HashSet;

use serde::Serialize;

use crate::model::FragmentId;
use crate::structure::{numbered_alias, prefix_of, Plan};
use crate::workspace::Workspace;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AliasStyle {
    /// DocDir short forms: consonant skeleton, `Txt`, `Ovrvw`.
    Short,
    /// Full words in CamelCase: `ErsteSchritte`.
    Words,
}

/// Maximal length of a generated alias.
const MAX_LEN: usize = 24;

fn is_vowel(c: char) -> bool {
    matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u')
}

/// ASCII transliteration (ä → ae …), other characters dropped.
fn ascii(word: &str) -> String {
    let mut w = String::new();
    for c in word.chars() {
        match c {
            'ä' => w.push_str("ae"),
            'ö' => w.push_str("oe"),
            'ü' => w.push_str("ue"),
            'Ä' => w.push_str("Ae"),
            'Ö' => w.push_str("Oe"),
            'Ü' => w.push_str("Ue"),
            'ß' => w.push_str("ss"),
            c if c.is_ascii_alphanumeric() => w.push(c),
            _ => {}
        }
    }
    w
}

/// Short form of one word: the first letter, a vowel directly after a
/// leading vowel (`Au…`, `Ei…`), then the consonants. Acronyms, numbers and
/// words of up to four letters (`Lang`, `Meta`) stay as they are.
pub fn short_word(word: &str) -> String {
    let w = ascii(word);
    if w.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
        return w;
    }
    if w.chars().count() <= 4 {
        // Kept, capitalized for CamelCase (`und` → `Und`, like DocDir's `PrpsAndScp`).
        let mut c = w.chars();
        return c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default();
    }
    let chars: Vec<char> = w.chars().collect();
    let mut out = String::new();
    out.push(chars[0].to_ascii_uppercase());
    for (i, &c) in chars.iter().enumerate().skip(1) {
        let keep = !is_vowel(c) || (i == 1 && is_vowel(chars[0]));
        if keep {
            out.push(c);
        }
    }
    // Too short to recognize (`Bauen` → `Bn`): keep the word.
    if out.chars().count() < 3 {
        let mut c = w.chars();
        return c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default();
    }
    out
}

/// Articles that carry no meaning in a name.
const FILLERS: &[&str] = &["der", "die", "das", "dem", "den", "des", "ein", "eine", "einer", "eines", "the", "a", "an"];

/// Words of a title or a CamelCase alias.
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in text.split(|c: char| !c.is_alphanumeric()) {
        // Split CamelCase (ErsteSchritte → Erste, Schritte); keep acronyms (HTMLExp → HTML, Exp).
        let chars: Vec<char> = part.chars().collect();
        let mut cur = String::new();
        for (i, &c) in chars.iter().enumerate() {
            let boundary = i > 0
                && c.is_uppercase()
                && (chars[i - 1].is_lowercase() || chars.get(i + 1).is_some_and(|n| n.is_lowercase()) && chars[i - 1].is_uppercase());
            if boundary && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            cur.push(c);
        }
        if !cur.is_empty() {
            out.push(cur);
        }
    }
    out
}

/// Alias of a title in the given style, at most 24 characters.
pub fn alias_in_style(title: &str, style: AliasStyle) -> String {
    let mut out = String::new();
    for w in words(title) {
        if style == AliasStyle::Short && FILLERS.contains(&w.to_lowercase().as_str()) {
            continue;
        }
        let part = match style {
            AliasStyle::Short => short_word(&w),
            AliasStyle::Words => {
                let a = ascii(&w);
                let mut c = a.chars();
                match c.next() {
                    Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
                    None => continue,
                }
            }
        };
        if part.is_empty() {
            continue;
        }
        if !out.is_empty() && out.len() + part.len() > MAX_LEN {
            break;
        }
        out.push_str(&part);
    }
    if out.is_empty() {
        return "Neu".into();
    }
    out.chars().take(MAX_LEN).collect()
}

/// Evidence of one alias: (short-form segments, full-word segments).
/// A segment that is its own short form is one (`Lst`, `Ppln`,
/// `Ausgngslg`); longer segments that would be shortened are full words.
/// Short segments with vowels (`Ref`, `Meta`) are no evidence.
pub fn evidence(alias: &str) -> (usize, usize) {
    if numbered_alias(alias).is_some() {
        return (0, 0);
    }
    let mut short = 0;
    let mut full = 0;
    for w in words(alias) {
        let w = ascii(&w);
        let n = w.chars().count();
        if n < 3 || w.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
            continue;
        }
        let vowels = w.chars().skip(1).filter(|c| is_vowel(*c)).count();
        if n <= 4 {
            // `Lst`, `Ppln` are short forms; `Ref`, `Meta` could be either.
            if vowels == 0 {
                short += 1;
            }
        } else if short_word(&w) == w {
            // Already its own short form (`Ausgngslg`, `Einstllngn`).
            short += 1;
        } else {
            full += 1;
        }
    }
    (short, full)
}

/// Fragments whose names are chosen by authors (not generated, imported or numbered IDs).
fn named(ws: &Workspace, id: FragmentId) -> bool {
    let f = ws.get(id);
    f.parent.is_some() && !f.generated && !f.dir.join("alias.txt").exists() && !ws.is_external(id)
}

/// The style of a document: the clear majority of its names, or None.
pub fn style_of(ws: &Workspace, article: FragmentId) -> Option<AliasStyle> {
    let (mut s, mut w) = (0, 0);
    for id in ws.walk(article) {
        if named(ws, id) {
            let (a, b) = evidence(&ws.get(id).alias);
            s += a;
            w += b;
        }
    }
    if s >= 2 && s >= 2 * w {
        Some(AliasStyle::Short)
    } else if w >= 2 && w >= 2 * s {
        Some(AliasStyle::Words)
    } else {
        None
    }
}

/// Style for a new fragment below `parent`: the document's, else short forms (DocDir convention).
pub fn style_for(ws: &Workspace, parent: FragmentId) -> AliasStyle {
    ws.article_of(parent).and_then(|a| style_of(ws, a)).unwrap_or(AliasStyle::Short)
}

/// Whether an alias clearly contradicts a style.
pub fn deviates(alias: &str, style: AliasStyle) -> bool {
    let (s, w) = evidence(alias);
    match style {
        AliasStyle::Short => w > 0 && w >= s,
        AliasStyle::Words => s > 0 && s > w,
    }
}

/// One rename to the document's style.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Restyle {
    pub from: String,
    pub to: String,
}

/// Directory name of `id` converted to `style` (prefix and `!` kept), if it deviates.
pub fn restyled_name(ws: &Workspace, id: FragmentId, style: AliasStyle, taken: &HashSet<String>) -> Option<String> {
    let f = ws.get(id);
    if !named(ws, id) || !deviates(&f.alias, style) {
        return None;
    }
    let prefix = prefix_of(&f.dir_name).map(|_| f.dir_name.split_once('_').map(|x| x.0).unwrap_or("")).map(|p| format!("{p}_"));
    let bang = if f.dir_name.ends_with('!') { "!" } else { "" };
    let mut alias = alias_in_style(&f.alias, style);
    // Short forms cannot be expanded to words: nothing to suggest.
    if alias == f.alias {
        return None;
    }
    let base = alias.clone();
    for k in 2.. {
        if alias != f.alias && !taken.contains(&alias) {
            break;
        }
        alias = format!("{base}{k}");
    }
    Some(format!("{}{alias}{bang}", prefix.unwrap_or_default()))
}

/// Renames converting all deviating names of a document to `style` (or its own style).
pub fn plan_restyle(ws: &Workspace, article: FragmentId, style: Option<AliasStyle>) -> Result<(Plan, AliasStyle), String> {
    let style = style.or_else(|| style_of(ws, article)).ok_or("the document has no clear naming style; choose one")?;
    let mut plan = Plan::default();
    for id in ws.walk(article) {
        let f = ws.get(id);
        let Some(parent) = f.parent else { continue };
        let taken: HashSet<String> = ws.get(parent).children.iter().filter(|c| **c != id).map(|c| ws.get(*c).alias.clone()).collect();
        if let Some(name) = restyled_name(ws, id, style, &taken) {
            // Renames of nested directories use the original paths; the
            // executor applies them deepest first.
            plan.renames.push((f.dir.clone(), f.dir.with_file_name(name)));
        }
    }
    // Deepest first, so that parents are renamed after their children.
    plan.renames.sort_by_key(|(from, _)| std::cmp::Reverse(from.components().count()));
    Ok((plan, style))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_forms_like_docdir() {
        assert_eq!(short_word("Overview"), "Ovrvw");
        assert_eq!(short_word("Ausgangslage"), "Ausgngslg");
        assert_eq!(short_word("Einstellungen"), "Einstllngn");
        assert_eq!(short_word("Phasen"), "Phsn");
        assert_eq!(short_word("Liste"), "Lst");
        assert_eq!(short_word("Meta"), "Meta");
        assert_eq!(short_word("Bauen"), "Bauen");
        assert_eq!(alias_in_style("Purpose and Scope", AliasStyle::Short), "PrpsAndScp");
        assert_eq!(short_word("HTML"), "HTML");
        assert_eq!(short_word("Ref"), "Ref");
        assert_eq!(short_word("Prüfungen"), "Prfngn");
        assert_eq!(alias_in_style("Abbreviation Table", AliasStyle::Short), "AbbrvtnTbl");
        assert_eq!(alias_in_style("Die erste Übersicht", AliasStyle::Short), "ErstUebrscht");
        assert_eq!(alias_in_style("ErsteSchritte", AliasStyle::Short), "ErstSchrtt");
        assert_eq!(alias_in_style("HTMLExport", AliasStyle::Short), "HTMLExprt");
        assert_eq!(alias_in_style("Purpose and Scope", AliasStyle::Words), "PurposeAndScope");
        assert_eq!(alias_in_style("  !!! ", AliasStyle::Short), "Neu");
    }

    #[test]
    fn evidence_and_deviation() {
        assert_eq!(evidence("Ppln"), (1, 0));
        assert_eq!(evidence("ErsteSchritte"), (0, 2));
        assert_eq!(evidence("Ref"), (0, 0));
        assert_eq!(evidence("STR-001"), (0, 0));
        assert!(deviates("Mysupersection", AliasStyle::Short));
        assert!(!deviates("Lst", AliasStyle::Short));
        assert!(!deviates("Ausgngslg", AliasStyle::Short));
        assert_eq!(evidence("Phsn"), (1, 0));
        assert_eq!(evidence("Ausgngslg"), (1, 0));
        assert_eq!(evidence("Schnittstellen"), (0, 1));
        assert!(deviates("AbbrvtnTbl", AliasStyle::Words));
    }
}
