//! Swapping two numbered IDs (`REQ-002!` ↔ `REQ-003!`) with a dependency
//! analysis shown before (STR-016).
//!
//! DocDir sorts fragments with numbered IDs by name, so their order can only
//! change by swapping the names. Links resolve by URN (`name.txt`) and stay
//! valid; what changes is the visible ID: link labels, PDF margin, lists.
//! The analysis lists the links to both fragments and every plain-text
//! mention of the two IDs; the user chooses which mentions follow the swap.
//! Everything is one plan (undo in one step).
//!
//! dd:urn:uuid:fbe1ec71-ae1f-4026-b346-91a61d0855bd?rel=implement

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::FragmentId;
use crate::structure::{delete_impact, edit, numbered_alias, today, Impact, Plan, PlanResult};
use crate::workspace::Workspace;

/// A plain-text mention of one of the two IDs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mention {
    pub path: PathBuf,
    /// Byte offset of the ID in the file.
    pub byte: usize,
    pub old: String,
    pub new: String,
    /// Line number (1-based) and the line, for the preview.
    #[serde(default)]
    pub line: usize,
    #[serde(default)]
    pub text: String,
    /// Column of the ID in `text` (characters), for the preview.
    #[serde(default)]
    pub col: usize,
}

/// What a swap affects (STR-016).
#[derive(Debug, Clone)]
pub struct SwapImpact {
    pub a: FragmentId,
    pub b: FragmentId,
    /// IDs without `!`.
    pub id_a: String,
    pub id_b: String,
    /// Links into both fragments: they stay valid and show the new IDs.
    pub links: Vec<Impact>,
    /// Plain-text mentions (link texts, prose, short titles).
    pub mentions: Vec<Mention>,
    /// Reference labels (`[][REQ-002]`, `[REQ-002]: dd:…`) left as they are:
    /// only names inside the text, the link follows the URN.
    pub labels: usize,
}

/// The two IDs (without `!`) if `a` and `b` can swap names.
pub fn check_swap(ws: &Workspace, a: FragmentId, b: FragmentId) -> PlanResult<(String, String)> {
    if a == b {
        return Err("choose two different fragments to swap".into());
    }
    let (fa, fb) = (ws.get(a), ws.get(b));
    if fa.parent.is_none() || fa.parent != fb.parent {
        return Err("only fragments on the same level can swap their IDs".into());
    }
    if ws.is_external(a) || ws.is_external(b) {
        return Err("imported and external documents are read-only".into());
    }
    let (Some(na), Some(nb)) = (numbered_alias(&fa.dir_name), numbered_alias(&fb.dir_name)) else {
        return Err("only fragments with numbered IDs can swap their IDs".into());
    };
    if na.0 != nb.0 {
        return Err("the IDs belong to different series".into());
    }
    if fa.alias_from_file || fb.alias_from_file {
        return Err("the ID is set in alias.txt; please edit it there".into());
    }
    Ok((fa.dir_name.trim_end_matches('!').to_string(), fb.dir_name.trim_end_matches('!').to_string()))
}

/// Occurrences of `id` as a whole word in `text`: (byte, is reference label).
fn occurrences(text: &str, id: &str) -> Vec<(usize, bool)> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = text[from..].find(id) {
        let s = from + i;
        let e = s + id.len();
        from = e;
        let before = text[..s].chars().next_back();
        let after = text[e..].chars().next();
        if before.is_some_and(|c| word(c) || c == '-') || after.is_some_and(word) {
            continue;
        }
        let line_start = text[..s].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let label = (text[..s].ends_with("][") && text[e..].starts_with(']'))
            || (text[line_start..s].trim_start() == "[" && text[e..].starts_with("]:"));
        out.push((s, label));
    }
    out
}

fn line_of(text: &str, byte: usize) -> (usize, String, usize) {
    let start = text[..byte].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let end = text[byte..].find('\n').map(|i| byte + i).unwrap_or(text.len());
    (text[..byte].matches('\n').count() + 1, text[start..end].to_string(), text[start..byte].chars().count())
}

/// Text files of a fragment searched for mentions: content and meta data.
fn searched_files(ws: &Workspace, id: FragmentId) -> Vec<PathBuf> {
    let f = ws.get(id);
    let mut out = Vec::new();
    if let Some(c) = &f.content_file {
        if f.text.is_some() || c.ends_with(".md") || c.ends_with(".txt") || c.ends_with(".csv") {
            out.push(f.dir.join(c));
        }
    }
    if let Some(m) = &f.meta_file {
        out.push(f.dir.join(m));
    }
    out
}

/// Mentions of the two IDs in a text file (`path` for the result).
pub fn mentions_in(path: &Path, text: &str, id_a: &str, id_b: &str) -> (Vec<Mention>, usize) {
    let mut out = Vec::new();
    let mut labels = 0;
    for (old, new) in [(id_a, id_b), (id_b, id_a)] {
        for (byte, label) in occurrences(text, old) {
            if label {
                labels += 1;
                continue;
            }
            let (line, l, col) = line_of(text, byte);
            out.push(Mention { path: path.to_path_buf(), byte, old: old.into(), new: new.into(), line, text: l, col });
        }
    }
    out.sort_by_key(|m| m.byte);
    (out, labels)
}

/// Links and mentions affected by swapping the IDs of `a` and `b` (STR-016).
/// Only loaded documents are searched.
pub fn swap_impact(ws: &Workspace, a: FragmentId, b: FragmentId) -> PlanResult<SwapImpact> {
    let (id_a, id_b) = check_swap(ws, a, b)?;
    let mut links = delete_impact(ws, a);
    for l in delete_impact(ws, b) {
        if !links.iter().any(|x| x.id == l.id) {
            links.push(l);
        }
    }
    let mut mentions = Vec::new();
    let mut labels = 0;
    for f in &ws.fragments {
        if ws.is_external(f.id) {
            continue;
        }
        for path in searched_files(ws, f.id) {
            let Ok(text) = fs::read_to_string(&path) else { continue };
            if !text.contains(id_a.as_str()) && !text.contains(id_b.as_str()) {
                continue;
            }
            let (m, l) = mentions_in(&path, &text, &id_a, &id_b);
            mentions.extend(m);
            labels += l;
        }
    }
    Ok(SwapImpact { a, b, id_a, id_b, links, mentions, labels })
}

/// Plans the swap: the selected mentions are replaced, the directories
/// renamed over a temporary name (`.vdd-swap-…`), and the swap is logged
/// (LIN-001). URNs, contents and links stay.
pub fn plan_swap_ids(ws: &Workspace, a: FragmentId, b: FragmentId, mentions: &[Mention], lineage: Option<PathBuf>) -> PlanResult<Plan> {
    let (id_a, id_b) = check_swap(ws, a, b)?;
    let mut plan = Plan::default();
    let mut by_file: BTreeMap<PathBuf, Vec<&Mention>> = BTreeMap::new();
    for m in mentions {
        let ok = (m.old == id_a && m.new == id_b) || (m.old == id_b && m.new == id_a);
        if !ok {
            return Err(format!("not a mention of {id_a} or {id_b}: {}", m.old));
        }
        by_file.entry(m.path.clone()).or_default().push(m);
    }
    for (path, mut ms) in by_file {
        let old = fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        ms.sort_by_key(|m| std::cmp::Reverse(m.byte));
        ms.dedup_by_key(|m| m.byte);
        let mut new = old.clone();
        for m in ms {
            if old.get(m.byte..m.byte + m.old.len()) != Some(m.old.as_str()) {
                return Err(format!("the file has changed since the operation was planned: {}", path.display()));
            }
            new.replace_range(m.byte..m.byte + m.old.len(), &m.new);
        }
        plan.edits.push(edit(&path, &old, 0, old.len(), new));
    }
    let (fa, fb) = (ws.get(a), ws.get(b));
    let tmp = fa.dir.with_file_name(format!(".vdd-swap-{}", fa.dir_name));
    plan.renames.push((fa.dir.clone(), tmp.clone()));
    plan.renames.push((fb.dir.clone(), fa.dir.clone()));
    plan.renames.push((tmp, fb.dir.clone()));
    if let Some(file) = lineage {
        plan.lineage.push(
            serde_json::json!({
                "op": "swap-ids",
                "date": today(),
                "urns": [fa.urn, fb.urn],
                "renames": [[fa.dir_name, fb.dir_name], [fb.dir_name, fa.dir_name]],
            })
            .to_string(),
        );
        plan.lineage_file = Some(file);
    }
    plan.focus = Some(fb.dir.clone());
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_words_and_labels() {
        let t = "REQ-01 und REQ-012, XREQ-01, siehe [][REQ-01] und [REQ-01](dd:x).\n[REQ-01]: dd:urn:uuid:1\nREQ-01.";
        let found = occurrences(t, "REQ-01");
        let plain: Vec<usize> = found.iter().filter(|x| !x.1).map(|x| x.0).collect();
        assert_eq!(plain.len(), 3, "{found:?}");
        assert_eq!(found.iter().filter(|x| x.1).count(), 2);
        let (m, labels) = mentions_in(Path::new("t.md"), t, "REQ-01", "REQ-02");
        assert_eq!((m.len(), labels), (3, 2));
        assert_eq!(m[0].line, 1);
        assert_eq!(m[2].line, 3);
    }
}
