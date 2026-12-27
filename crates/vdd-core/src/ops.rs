//! Further structure operations of the visual editor: copy (EDT-012), split
//! and merge texts (STR-007, LIN-001 … LIN-004), meta data and item files
//! (EDT-009, STR-005), split tables and lists (EDT-006, EDT-007),
//! annotations (EDT-011), templates and collections (STR-008, SCH-005,
//! SCH-006). Like [`crate::structure`], operations are planned here and
//! executed by the host; existing URNs are never changed (STR-003).
//!
//! dd:urn:uuid:805c9d94-f065-4e2c-b906-d0604932e9ba?rel=implement

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::model::{Content, FragmentId};
use crate::structure::{
    self as st, alias_from_title, edit, html_escape, lf_text, meta_yaml, new_dir_name, target_slot, text_file, today, yaml_scalar,
    CreateFile, LinkId, NewContent, Placement, Plan, PlanResult, Resolution, TextEdit,
};
use crate::workspace::{LinkKind, Workspace};

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("valid regex"))
}

pub(crate) fn read(path: &Path) -> PlanResult<String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Replaces the whole content of `path` (read as `old`).
pub(crate) fn replace_file(path: &Path, old: &str, new: String) -> TextEdit {
    edit(path, old, 0, old.len(), new)
}

pub(crate) fn log(plan: &mut Plan, file: Option<PathBuf>, entry: serde_json::Value) {
    if let Some(f) = file {
        plan.lineage.push(entry.to_string());
        plan.lineage_file = Some(f);
    }
}

fn new_name_file(dir: &Path) -> (CreateFile, String) {
    let urn = crate::new_urn();
    (text_file(dir.join("name.txt"), format!("{urn}\n")), urn)
}

/// Edits pointing all links into `targets` to `urn`; links from fragments in
/// `skip` are left alone (they are rewritten or deleted by the caller).
fn redirect(ws: &Workspace, targets: &[FragmentId], urn: &str, skip: &HashSet<FragmentId>) -> PlanResult<Vec<TextEdit>> {
    let mut texts: HashMap<PathBuf, String> = HashMap::new();
    let mut out = Vec::new();
    for &t in targets {
        let Some(turn) = &ws.get(t).urn else { continue };
        for r in ws.incoming(turn) {
            if r.kind == LinkKind::Implicit || skip.contains(&r.from) {
                continue;
            }
            let l = ws.link(*r);
            let path = ws.get(r.from).dir.join(&l.file);
            if !texts.contains_key(&path) {
                texts.insert(path.clone(), read(&path)?);
            }
            let text = &texts[&path];
            out.push(edit(&path, text, l.start.byte, l.end.byte, l.raw.replacen(&l.uri.urn, urn, 1)));
        }
    }
    out.sort_by(|a, b| (&a.path, a.start.byte).cmp(&(&b.path, b.start.byte)));
    out.dedup_by(|b, a| a.path == b.path && b.start.byte < a.end.byte);
    Ok(out)
}

pub(crate) fn markdown_file(ws: &Workspace, id: FragmentId) -> Option<PathBuf> {
    let f = ws.get(id);
    (matches!(f.content, Content::Markdown) && f.content_file.as_deref() == Some("text.md")).then(|| f.dir.join("text.md"))
}

// ------------------------------------------------------- reference labels

/// `[Label]: dd:…` lines.
fn is_def(line: &str) -> Option<(String, String)> {
    static DEF: OnceLock<Regex> = OnceLock::new();
    let c = re(&DEF, r"^\[([^\]\n]+)\]:\s*(\S.*)$").captures(line.trim_end())?;
    Some((c[1].to_string(), c[2].trim().to_string()))
}

/// Body lines and reference definitions of a Markdown text. Lines in code
/// blocks are text; indented lines after a footnote belong to it.
pub(crate) fn split_defs(text: &str) -> (String, Vec<(String, String)>) {
    let mut body = Vec::new();
    let mut defs: Vec<(String, String)> = Vec::new();
    let mut fence: Option<String> = None;
    let mut footnote = false;
    for line in text.lines() {
        let marks: String = line.trim_start().chars().take_while(|c| matches!(c, '`' | '~')).collect();
        if let Some(open) = &fence {
            if marks.starts_with(open.as_str()) {
                fence = None;
            }
            body.push(line);
            continue;
        }
        if footnote && line.starts_with("    ") {
            let last = defs.last_mut().expect("a footnote came before");
            last.1.push('\n');
            last.1.push_str(line);
            continue;
        }
        footnote = false;
        if marks.len() >= 3 && !line.trim_start()[marks.len()..].contains('`') {
            fence = Some(marks);
        }
        match is_def(line) {
            Some(d) => {
                footnote = d.0.starts_with('^');
                defs.push(d);
            }
            None => body.push(line),
        }
    }
    (body.join("\n").trim_end().to_string(), defs)
}

/// Whether `body` uses reference label `label` (`[x][L]`, `[L][]`, `[L]`).
pub(crate) fn uses(body: &str, label: &str) -> bool {
    body.to_lowercase().contains(&format!("[{}]", label.to_lowercase()))
}

/// Union of definitions; an error if one label has two different targets.
pub(crate) fn merge_defs(sets: &[&[(String, String)]]) -> PlanResult<Vec<(String, String)>> {
    let mut out: Vec<(String, String)> = Vec::new();
    for set in sets {
        for (l, u) in set.iter() {
            match out.iter().find(|(x, _)| x.eq_ignore_ascii_case(l)) {
                Some((_, v)) if v != u => return Err(format!("reference label '{l}' is defined differently in both texts")),
                Some(_) => {}
                None => out.push((l.clone(), u.clone())),
            }
        }
    }
    Ok(out)
}

/// Body plus the definitions it uses.
pub(crate) fn with_defs(body: &str, defs: &[(String, String)]) -> String {
    let used: Vec<String> = defs.iter().filter(|(l, _)| uses(body, l)).map(|(l, u)| format!("[{l}]: {u}")).collect();
    let mut s = body.trim_end().to_string();
    if !used.is_empty() {
        s.push_str("\n\n");
        s.push_str(&used.join("\n"));
    }
    lf_text(&s)
}

// -------------------------------------------------------------------- copy

/// Old → new URN for every `name.txt` below `src`.
fn urn_map(src: &Path, map: &mut Vec<(String, String)>) {
    let Ok(entries) = fs::read_dir(src) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            urn_map(&p, map);
        } else if e.file_name() == "name.txt" {
            if let Ok(t) = fs::read_to_string(&p) {
                let old = t.lines().next().unwrap_or("").trim().to_string();
                if !old.is_empty() {
                    map.push((old, crate::new_urn()));
                }
            }
        }
    }
}

/// Copies a directory tree into the plan: `name.txt` files get new URNs,
/// links inside the tree are pointed to the copies, and `{{title}}`,
/// `{{alias}}`, `{{date}}` are replaced in text files.
fn copy_tree(src: &Path, dst: &Path, plan: &mut Plan, vars: &[(&str, &str)], skip: &dyn Fn(&Path) -> bool) -> PlanResult<()> {
    let mut urns = Vec::new();
    urn_map(src, &mut urns);
    copy_tree_with(src, dst, plan, vars, skip, &urns)
}

fn copy_tree_with(
    src: &Path,
    dst: &Path,
    plan: &mut Plan,
    vars: &[(&str, &str)],
    skip: &dyn Fn(&Path) -> bool,
    urns: &[(String, String)],
) -> PlanResult<()> {
    let mut entries: Vec<_> = fs::read_dir(src).map_err(|e| format!("{}: {e}", src.display()))?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        if skip(&p) {
            continue;
        }
        let target = dst.join(e.file_name());
        if p.is_dir() {
            copy_tree_with(&p, &target, plan, vars, skip, urns)?;
            continue;
        }
        let data = fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        match String::from_utf8(data) {
            Ok(mut text) => {
                let mut changed = false;
                if e.file_name() == "name.txt" {
                    let old = text.lines().next().unwrap_or("").trim();
                    let new = urns.iter().find(|(o, _)| o == old).map(|x| x.1.clone()).unwrap_or_else(crate::new_urn);
                    text = format!("{new}\n");
                    changed = true;
                } else if text.contains("urn:uuid:") {
                    for (old, new) in urns {
                        if text.contains(old.as_str()) {
                            text = text.replace(old.as_str(), new);
                            changed = true;
                        }
                    }
                }
                if !vars.is_empty() && text.contains("{{") {
                    for (k, v) in vars {
                        text = text.replace(&format!("{{{{{k}}}}}"), v);
                    }
                    changed = true;
                }
                if changed {
                    plan.creates.push(text_file(target, text));
                } else {
                    plan.creates.push(CreateFile { path: target, text: None, data: Some(text.into_bytes()) });
                }
            }
            Err(e) => plan.creates.push(CreateFile { path: target, text: None, data: Some(e.into_bytes()) }),
        }
    }
    Ok(())
}

/// Copies a fragment with its subtree (EDT-012); all copies get new URNs.
pub fn plan_copy(ws: &Workspace, id: FragmentId, anchor: FragmentId, placement: Placement) -> PlanResult<Plan> {
    let f = ws.get(id);
    if f.parent.is_none() {
        return Err("the document root cannot be copied".into());
    }
    let (parent, slot) = target_slot(ws, anchor, placement)?;
    let siblings = ws.get(parent).children.clone();
    let mut plan = Plan::default();
    let name = new_dir_name(ws, &siblings, slot, &f.alias, &mut plan);
    let dir = ws.get(parent).dir.join(&name);
    copy_tree(&f.dir, &dir, &mut plan, &[], &|_| false)?;
    plan.focus = Some(dir);
    Ok(plan)
}

// ---------------------------------------------------------- split / merge

/// Splits a Markdown text into two fragments (STR-007). The first part
/// keeps the URN (LIN-002); with `relate`, the new part gets a relation
/// `split-from` to the original (LIN-004).
pub fn plan_split(
    ws: &Workspace,
    id: FragmentId,
    first: &str,
    second: &str,
    relate: bool,
    lineage: Option<PathBuf>,
) -> PlanResult<Plan> {
    let f = ws.get(id);
    let path = markdown_file(ws, id).ok_or("only Markdown texts can be split")?;
    if first.trim().is_empty() || second.trim().is_empty() {
        return Err("nothing to split: both parts need text".into());
    }
    let urn = f.urn.clone().ok_or("the fragment has no URN")?;
    let old = read(&path)?;
    let (_, old_defs) = split_defs(&old);
    let (b1, d1) = split_defs(first);
    let (b2, d2) = split_defs(second);
    let defs = merge_defs(&[&old_defs, &d1, &d2])?;
    // Text before the subfragments stays before them.
    let placement = if f.children.is_empty() { Placement::After } else { Placement::FirstChild };
    let mut plan = st::plan_insert(ws, id, placement, &NewContent::Text { markdown: with_defs(&b2, &defs), relations: Vec::new() })?;
    let new_dir = plan.focus.clone().expect("insert sets focus");
    let new_urn = plan
        .creates
        .iter()
        .find(|c| c.path == new_dir.join("name.txt"))
        .and_then(|c| c.text.as_deref())
        .unwrap_or_default()
        .trim()
        .to_string();
    plan.edits.push(replace_file(&path, &old, with_defs(&b1, &defs)));
    if relate {
        plan.creates.push(text_file(new_dir.join("relations.list"), format!("dd:{urn}?rel=split-from\n")));
    }
    log(
        &mut plan,
        lineage,
        serde_json::json!({ "op": "split", "date": today(), "urn": urn, "alias": ws.alias_path(id), "successors": [urn, new_urn] }),
    );
    Ok(plan)
}

/// Merges the following sibling into a Markdown text (STR-007). The URN of
/// `id` stays; links to the merged fragment are resolved as given, by
/// default pointed to `id` (LIN-002).
pub fn plan_merge(
    ws: &Workspace,
    id: FragmentId,
    resolutions: Option<&[(LinkId, Resolution)]>,
    lineage: Option<PathBuf>,
) -> PlanResult<Plan> {
    let next = next_sibling(ws, id).ok_or("there is no following fragment to merge")?;
    let (f, n) = (ws.get(id), ws.get(next));
    let (Some(pa), Some(pb)) = (markdown_file(ws, id), markdown_file(ws, next)) else {
        return Err("only Markdown texts can be merged".into());
    };
    if !n.children.is_empty() {
        return Err("the following fragment has subfragments".into());
    }
    let urn = f.urn.clone().ok_or("the fragment has no URN")?;
    let (a, b) = (read(&pa)?, read(&pb)?);
    let (ba, da) = split_defs(&a);
    let (bb, db) = split_defs(&b);
    let defs = merge_defs(&[&da, &db])?;
    let mut merged = with_defs(&format!("{}\n\n{}", ba.trim_end(), bb.trim()), &defs);
    if let Some(nu) = &n.urn {
        merged = merged.replace(nu.as_str(), &urn);
    }
    let default: Vec<(LinkId, Resolution)> = st::delete_impact(ws, next)
        .into_iter()
        .map(|i| (i.id, Resolution::Update { urn: urn.clone() }))
        .collect();
    let mut plan = st::plan_delete(ws, next, resolutions.unwrap_or(&default), None)?;
    plan.edits.retain(|e| e.path != pa && e.path != pb);
    plan.edits.push(replace_file(&pa, &a, merged));
    // Relations of both fragments.
    let rel_a = fs::read_to_string(f.dir.join("relations.list")).unwrap_or_default();
    let rel_b = fs::read_to_string(n.dir.join("relations.list")).unwrap_or_default();
    if !rel_b.trim().is_empty() {
        let mut lines: Vec<&str> = rel_a.lines().filter(|l| !l.trim().is_empty()).collect();
        for l in rel_b.lines().filter(|l| !l.trim().is_empty()) {
            if !lines.contains(&l) {
                lines.push(l);
            }
        }
        let text = lines.join("\n").replace(n.urn.as_deref().unwrap_or("\u{0}"), &urn);
        plan.creates.push(text_file(f.dir.join("relations.list"), lf_text(&text)));
    }
    log(
        &mut plan,
        lineage,
        serde_json::json!({ "op": "merge", "date": today(), "urns": [n.urn], "alias": ws.alias_path(next), "successors": [urn] }),
    );
    plan.focus = Some(f.dir.clone());
    Ok(plan)
}

fn next_sibling(ws: &Workspace, id: FragmentId) -> Option<FragmentId> {
    let parent = ws.get(id).parent?;
    let sib = &ws.get(parent).children;
    let i = sib.iter().position(|c| *c == id)?;
    sib.get(i + 1).copied()
}

// ---------------------------------------------------------------- meta data

/// Changes of the meta data form (EDT-009, STR-005).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaEdit {
    /// New field values; `null`, `""` or `[]` removes a field.
    #[serde(default)]
    pub fields: BTreeMap<String, serde_json::Value>,
    /// New `type.txt`; `""` removes it.
    #[serde(default)]
    pub item_type: Option<String>,
    /// New `class.list`; empty removes it.
    #[serde(default)]
    pub classes: Option<Vec<String>>,
}

fn render_field(key: &str, v: &serde_json::Value) -> Option<String> {
    use serde_json::Value as V;
    let k = if key.starts_with('@') || key.contains(' ') { format!("\"{key}\"") } else { key.to_string() };
    let scalar = |x: &V| match x {
        V::String(s) if !s.trim().is_empty() => Some(yaml_scalar(s)),
        V::Number(n) => Some(n.to_string()),
        V::Bool(b) => Some(b.to_string()),
        _ => None,
    };
    match v {
        V::Array(a) => {
            let items: Vec<String> = a.iter().filter_map(scalar).collect();
            (!items.is_empty()).then(|| format!("{k}:\n{}", items.iter().map(|i| format!("  - {i}\n")).collect::<String>()))
        }
        x => scalar(x).map(|s| format!("{k}: {s}\n")),
    }
}

/// Key of a top-level line of `meta.yaml`, if it starts a field.
fn yaml_key(line: &str) -> Option<String> {
    if line.starts_with([' ', '\t', '-', '#']) || line.trim().is_empty() {
        return None;
    }
    if let Some(rest) = line.strip_prefix('"').or_else(|| line.strip_prefix('\'')) {
        return rest.find(['"', '\'']).map(|i| rest[..i].to_string());
    }
    let end = line.find(": ").or_else(|| line.trim_end().strip_suffix(':').map(|s| s.len()))?;
    Some(line[..end].to_string())
}

/// Sets or removes fields in a YAML text; other lines and comments stay.
pub fn set_yaml_fields(old: &str, fields: &BTreeMap<String, serde_json::Value>) -> String {
    let mut blocks: Vec<(Option<String>, String)> = Vec::new();
    for line in old.split_inclusive('\n') {
        match yaml_key(line) {
            Some(k) => blocks.push((Some(k), line.to_string())),
            None => match blocks.last_mut() {
                Some((Some(_), text)) if line.starts_with([' ', '\t', '-']) => text.push_str(line),
                _ => blocks.push((None, line.to_string())),
            },
        }
    }
    for (key, value) in fields {
        let rendered = render_field(key, value);
        match blocks.iter_mut().find(|(k, _)| k.as_deref() == Some(key.as_str())) {
            Some(block) => block.1 = rendered.unwrap_or_default(),
            None => {
                if let Some(r) = rendered {
                    if let Some(last) = blocks.last_mut() {
                        if !last.1.ends_with('\n') {
                            last.1.push('\n');
                        }
                    }
                    blocks.push((Some(key.clone()), r));
                }
            }
        }
    }
    blocks.into_iter().map(|b| b.1).collect()
}

/// Top-level JSON object with its keys in file order.
struct OrderedObject(Vec<(String, serde_json::Value)>);

impl<'de> Deserialize<'de> for OrderedObject {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = OrderedObject;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> Result<OrderedObject, A::Error> {
                let mut out = Vec::new();
                while let Some((k, v)) = m.next_entry::<String, serde_json::Value>()? {
                    out.push((k, v));
                }
                Ok(OrderedObject(out))
            }
        }
        d.deserialize_map(V)
    }
}

/// Sets or removes fields of a `meta.json`; other keys keep their order.
pub fn set_json_fields(old: &str, fields: &BTreeMap<String, serde_json::Value>) -> Result<String, String> {
    use serde_json::Value as V;
    let mut obj = if old.trim().is_empty() { OrderedObject(Vec::new()) } else { serde_json::from_str::<OrderedObject>(old).map_err(|e| e.to_string())? };
    for (key, value) in fields {
        let empty = match value {
            V::Null => true,
            V::String(s) => s.trim().is_empty(),
            V::Array(a) => a.is_empty(),
            _ => false,
        };
        match (obj.0.iter().position(|(k, _)| k == key), empty) {
            (Some(i), true) => {
                obj.0.remove(i);
            }
            (Some(i), false) => obj.0[i].1 = value.clone(),
            (None, false) => obj.0.push((key.clone(), value.clone())),
            (None, true) => {}
        }
    }
    let members: Vec<String> = obj
        .0
        .iter()
        .map(|(k, v)| {
            let value = serde_json::to_string_pretty(v).unwrap_or_default().replace('\n', "\n  ");
            format!("  {}: {value}", serde_json::to_string(k).unwrap_or_default())
        })
        .collect();
    Ok(if members.is_empty() { "{}\n".to_string() } else { format!("{{\n{}\n}}\n", members.join(",\n")) })
}

/// Adds and removes relations (`relations.list` or `relations.json`), REF-004.
pub fn plan_relations(ws: &Workspace, id: FragmentId, add: &[String], remove: &[String]) -> PlanResult<Plan> {
    let f = ws.get(id);
    let list = f.dir.join("relations.list");
    let json = f.dir.join("relations.json");
    let mut plan = Plan::default();
    if json.is_file() && !list.is_file() {
        let old = read(&json)?;
        let mut v: serde_json::Value = serde_json::from_str(&old).map_err(|e| format!("relations.json: {e}"))?;
        match &mut v {
            serde_json::Value::Array(a) => {
                a.retain(|x| !x.as_str().is_some_and(|s| remove.iter().any(|r| r == s)));
                a.extend(add.iter().map(|s| serde_json::Value::String(s.clone())));
            }
            serde_json::Value::Object(o) => {
                o.retain(|_, x| !x.as_str().is_some_and(|s| remove.iter().any(|r| r == s)));
                let mut n = o.len();
                for s in add {
                    while o.contains_key(&n.to_string()) {
                        n += 1;
                    }
                    o.insert(n.to_string(), serde_json::Value::String(s.clone()));
                }
            }
            _ => return Err("relations.json: expected a list".into()),
        }
        plan.edits.push(replace_file(&json, &old, format!("{}\n", serde_json::to_string_pretty(&v).unwrap_or_default())));
    } else {
        let old = fs::read_to_string(&list).unwrap_or_default();
        let mut lines: Vec<&str> = old.lines().filter(|l| !remove.iter().any(|r| r == l.trim())).collect();
        for a in add {
            if !lines.iter().any(|l| l.trim() == a) {
                lines.push(a);
            }
        }
        let new = if lines.is_empty() { String::new() } else { format!("{}\n", lines.join("\n")) };
        if list.is_file() {
            if new.is_empty() {
                plan.deletes.push(list);
            } else if new != old {
                plan.edits.push(replace_file(&list, &old, new));
            }
        } else if !new.is_empty() {
            plan.creates.push(text_file(list, new));
        }
    }
    plan.focus = Some(f.dir.clone());
    Ok(plan)
}

/// Plans meta data, `type.txt` and `class.list` changes of a fragment.
pub fn plan_meta(ws: &Workspace, id: FragmentId, e: &MetaEdit) -> PlanResult<Plan> {
    let f = ws.get(id);
    let mut plan = Plan::default();
    if !e.fields.is_empty() && f.meta_file.as_deref() == Some("meta.json") {
        // STR-005: meta.json is written as JSON, keys keep their order.
        let path = f.dir.join("meta.json");
        let old = read(&path)?;
        let new = set_json_fields(&old, &e.fields).map_err(|err| format!("meta.json: {err}"))?;
        if new != old {
            plan.edits.push(replace_file(&path, &old, new));
        }
    } else if !e.fields.is_empty() {
        let path = f.dir.join("meta.yaml");
        let old = fs::read_to_string(&path).unwrap_or_default();
        let new = set_yaml_fields(&old, &e.fields);
        if path.is_file() {
            if new != old {
                plan.edits.push(replace_file(&path, &old, new));
            }
        } else if !new.trim().is_empty() {
            plan.creates.push(text_file(path, new));
        }
    }
    if let Some(t) = &e.item_type {
        let p = f.dir.join("type.txt");
        if t.trim().is_empty() {
            if p.is_file() {
                plan.deletes.push(p);
            }
        } else if f.item_type.as_deref() != Some(t.trim()) {
            plan.creates.push(text_file(p, format!("{}\n", t.trim())));
        }
    }
    if let Some(classes) = &e.classes {
        let p = f.dir.join("class.list");
        let list: Vec<&str> = classes.iter().map(|c| c.trim()).filter(|c| !c.is_empty()).collect();
        if list.is_empty() {
            if p.is_file() {
                plan.deletes.push(p);
            }
        } else if list != f.classes.iter().map(String::as_str).collect::<Vec<_>>() {
            plan.creates.push(text_file(p, format!("{}\n", list.join("\n"))));
        }
    }
    plan.focus = Some(f.dir.clone());
    Ok(plan)
}

// ------------------------------------------------------------- annotations

/// `user.name` of Git at `dir`, the author of new annotations (EDT-011).
pub fn git_user(dir: &Path) -> Option<String> {
    use std::process::Stdio;
    let out = crate::proc::local("git").args(["config", "user.name"]).current_dir(dir).stdin(Stdio::null()).stderr(Stdio::null()).hidden().output().ok()?;
    let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !name.is_empty()).then_some(name)
}

/// Adds an annotation (`@Note_…`, or `@@Note_…` for the item) with a text, the
/// time and its author (EDT-011).
///
/// The directory is named after the time (UTC) with a random suffix, so that
/// comments of several branches merge without a conflict (COL-005). `_` sorts
/// after digits: older numbered names (`@Note`, `@Note2`) stay in front.
pub fn plan_annotation(ws: &Workspace, id: FragmentId, text: &str, item_level: bool, author: Option<&str>) -> PlanResult<Plan> {
    let f = ws.get(id);
    if text.trim().is_empty() {
        return Err("the comment is empty".into());
    }
    let prefix = if item_level { "@@" } else { "@" };
    let now = st::now_utc();
    let stamp: String = now.chars().filter(|c| !matches!(c, '-' | ':')).collect();
    let dir = loop {
        let random = crate::new_urn();
        let dir = f.dir.join(format!("{prefix}Note_{stamp}-{}", &random["urn:uuid:".len()..][..4]));
        if !dir.exists() {
            break dir;
        }
    };
    let mut meta = format!("date: {}\n", yaml_scalar(&now));
    if let Some(a) = author {
        meta.push_str(&format!("author: {}\n", yaml_scalar(a)));
    }
    let mut plan = Plan::default();
    plan.creates.push(text_file(dir.join("text.md"), lf_text(text.trim())));
    plan.creates.push(text_file(dir.join("meta.yaml"), meta));
    plan.focus = Some(f.dir.clone());
    Ok(plan)
}

// ---------------------------------------------------------------- tables

/// Cells of one CSV line (RFC 4180 quoting).
pub fn csv_cells(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            ('"', true) => quoted = false,
            ('"', false) if cur.trim().is_empty() => {
                cur.clear();
                quoted = true;
            }
            (',', false) => out.push(std::mem::take(&mut cur)),
            (c, _) => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// One CSV line; cells with comma, quote or outer spaces are quoted.
pub fn csv_line(cells: &[String]) -> String {
    cells
        .iter()
        .map(|c| {
            if c.contains([',', '"', '\n']) || c.trim() != c {
                format!("\"{}\"", c.replace('"', "\"\""))
            } else {
                c.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

pub(crate) type Table = (Vec<String>, Vec<Vec<String>>, Option<String>);

/// Header and rows of a text that consists of one Markdown pipe table.
pub(crate) fn parse_md_table(text: &str) -> Option<Table> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.len() < 2 || !lines.iter().all(|l| l.starts_with('|')) {
        return None;
    }
    let cells = crate::md_table::row_cells;
    if !cells(lines[1]).iter().all(|c| !c.is_empty() && c.chars().all(|x| matches!(x, '-' | ':' | ' '))) {
        return None;
    }
    Some((cells(lines[0]), lines[2..].iter().map(|l| cells(l)).collect(), None))
}

fn html_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
}

/// Repairs the known problems in the content of a fragment (CHK-004, CHK-006).
pub fn plan_repair_text(ws: &Workspace, id: FragmentId) -> PlanResult<Plan> {
    let f = ws.get(id);
    if f.generated || f.yaml_source.is_some() || ws.is_external(id) {
        return Err("the text is generated or comes from fragment.yaml".into());
    }
    let path = f.dir.join(f.content_file.as_ref().ok_or("the fragment has no content")?);
    let text = crate::text_check::repair(&f.content, &read(&path)?).ok_or("nothing to repair")?;
    let mut plan = Plan::default();
    plan.creates.push(text_file(path, text));
    plan.focus = Some(f.dir.clone());
    Ok(plan)
}

/// Turns a CSV or Markdown table into a split table: one subfragment per
/// row (`text.row.csv`), so that rows can be referenced (EDT-006).
pub fn plan_split_table(ws: &Workspace, id: FragmentId) -> PlanResult<Plan> {
    let f = ws.get(id);
    if !f.children.is_empty() {
        return Err("the fragment already has subfragments".into());
    }
    let file = f.content_file.clone().ok_or("the fragment has no content")?;
    let path = f.dir.join(&file);
    let text = read(&path)?;
    let (header, rows, caption) = match f.content {
        Content::Csv => crate::table_check::parse_csv(&text),
        Content::Markdown => parse_md_table(&text).ok_or("the text is not a single Markdown table")?,
        _ => return Err("only CSV and Markdown tables can be split".into()),
    };
    if rows.is_empty() {
        return Err("the table has no rows".into());
    }
    let mut html = String::from("<table>\n");
    if let Some(c) = &caption {
        html.push_str(&format!("<caption>{}</caption>\n", html_escape(c)));
    }
    html.push_str("<thead>\n <tr>\n");
    for h in &header {
        html.push_str(&format!("  <th>{}</th>\n", html_escape(h)));
    }
    html.push_str(" </tr>\n</thead>\n<tbody><tr data-dd-placeholder=\"subfragments\" /></tbody>\n</table>\n");
    let mut plan = Plan::default();
    plan.creates.push(text_file(f.dir.join("text.txt"), html));
    if file != "text.txt" {
        plan.deletes.push(path);
    }
    let width = rows.len().to_string().len().max(2);
    for (i, r) in rows.iter().enumerate() {
        let d = f.dir.join(format!("{:0width$}", i + 1));
        plan.creates.push(new_name_file(&d).0);
        plan.creates.push(text_file(d.join("text.row.csv"), format!("{}\n", csv_line(r))));
    }
    plan.focus = Some(f.dir.clone());
    Ok(plan)
}

/// Turns a split table back into one `text.csv`; links to rows are pointed
/// to the table (EDT-006, LIN-001).
pub fn plan_join_table(ws: &Workspace, id: FragmentId, lineage: Option<PathBuf>) -> PlanResult<Plan> {
    static TH: OnceLock<Regex> = OnceLock::new();
    static CAP: OnceLock<Regex> = OnceLock::new();
    static TABLE: OnceLock<Regex> = OnceLock::new();
    let f = ws.get(id);
    let text = f.text.clone().unwrap_or_default();
    if !matches!(f.content, Content::Html) || !text.contains("data-dd-placeholder=\"subfragments\"") {
        return Err("the fragment is not a split table".into());
    }
    if re(&TABLE, r"(?s)<table.*</table>").replace(&text, "").trim() != "" {
        return Err("the table text contains more than the table".into());
    }
    let rows: Vec<&crate::model::Fragment> = f.children.iter().map(|c| ws.get(*c)).collect();
    if rows.is_empty() || rows.iter().any(|r| !matches!(r.content, Content::CsvRow) || !r.children.is_empty()) {
        return Err("all subfragments must be table rows".into());
    }
    let header: Vec<String> = re(&TH, r"(?s)<th(?:\s[^>]*)?>(.*?)</th>").captures_iter(&text).map(|c| html_unescape(c[1].trim())).collect();
    let caption = re(&CAP, r"(?s)<caption[^>]*>(.*?)</caption>").captures(&text).map(|c| html_unescape(c[1].trim()));
    let mut csv = format!("{}\n", csv_line(&header));
    for r in &rows {
        csv.push_str(r.text.as_deref().unwrap_or("").lines().next().unwrap_or(""));
        csv.push('\n');
    }
    if let Some(c) = caption {
        // DocDir: a row of empty fields, then the caption with as many fields as the header.
        let n = header.len().max(1);
        let mut cap = vec![String::new(); n];
        csv.push_str(&format!("{}\n", csv_line(&cap)));
        cap[0] = c;
        csv.push_str(&format!("{}\n", csv_line(&cap)));
    }
    let urn = f.urn.clone().ok_or("the fragment has no URN")?;
    let ids: Vec<FragmentId> = f.children.clone();
    let mut plan = Plan { edits: redirect(ws, &ids, &urn, &ids.iter().copied().collect())?, ..Default::default() };
    plan.creates.push(text_file(f.dir.join("text.csv"), csv));
    plan.deletes.push(f.dir.join("text.txt"));
    plan.deletes.extend(rows.iter().map(|r| r.dir.clone()));
    log(
        &mut plan,
        lineage,
        serde_json::json!({ "op": "join-table", "date": today(), "urns": rows.iter().filter_map(|r| r.urn.clone()).collect::<Vec<_>>(), "alias": ws.alias_path(id), "successors": [urn] }),
    );
    plan.focus = Some(f.dir.clone());
    Ok(plan)
}

// ----------------------------------------------------------------- lists

const LIST_PLACEHOLDER: &str = "<ul><li data-dd-placeholder=\"subfragments\"/></ul>";

fn bullet(line: &str) -> Option<&str> {
    ["- ", "* ", "+ "].iter().find_map(|b| line.strip_prefix(b))
}

/// Turns the list at the end of a Markdown text into a split list: one
/// subfragment (`type.txt` = `li`) per item (EDT-007).
pub fn plan_split_list(ws: &Workspace, id: FragmentId) -> PlanResult<Plan> {
    let f = ws.get(id);
    let path = markdown_file(ws, id).ok_or("only Markdown texts contain lists")?;
    if !f.children.is_empty() {
        return Err("the fragment already has subfragments".into());
    }
    let text = read(&path)?;
    let (body, defs) = split_defs(&text);
    let lines: Vec<&str> = body.lines().collect();
    // Start of the trailing list.
    let mut start = None;
    for (i, l) in lines.iter().enumerate().rev() {
        if bullet(l).is_some() {
            start = Some(i);
        } else if !(l.trim().is_empty() || l.starts_with("  ")) {
            break;
        }
    }
    let start = start.ok_or("the text does not end with a bullet list")?;
    let mut items: Vec<String> = Vec::new();
    for l in &lines[start..] {
        if let Some(rest) = bullet(l) {
            items.push(rest.to_string());
        } else if l.trim().is_empty() {
            if let Some(last) = items.last_mut() {
                last.push('\n');
            }
        } else if bullet(l.trim_start()).is_some() {
            return Err("nested lists cannot be split".into());
        } else if let Some(last) = items.last_mut() {
            last.push('\n');
            last.push_str(l.trim_start());
        }
    }
    let intro = lines[..start].join("\n").trim_end().to_string();
    let parent = if intro.is_empty() { LIST_PLACEHOLDER.to_string() } else { format!("{intro}\n\n{LIST_PLACEHOLDER}") };
    let mut plan = Plan::default();
    plan.edits.push(replace_file(&path, &text, with_defs(&parent, &defs)));
    let width = if items.len() >= 9 { 3 } else { 2 };
    let mut taken = HashSet::new();
    for (i, item) in items.iter().enumerate() {
        // Alias from the visible text: `[text][Label]` → `text`.
        static LINKREF: OnceLock<Regex> = OnceLock::new();
        let first = re(&LINKREF, r"\]\[[^\]]*\]|\]\([^)]*\)").replace_all(item.lines().next().unwrap_or(""), "");
        let base = crate::alias_style::alias_in_style(&first.replace('[', ""), crate::alias_style::style_for(ws, f.id));
        let mut alias = base.clone();
        for k in 2.. {
            if taken.insert(alias.clone()) {
                break;
            }
            alias = format!("{base}{k}");
        }
        let d = f.dir.join(format!("{:0width$}_{alias}", (i + 1) * 10));
        plan.creates.push(new_name_file(&d).0);
        plan.creates.push(text_file(d.join("meta.yaml"), meta_yaml(&[])));
        plan.creates.push(text_file(d.join("type.txt"), "li\n".into()));
        plan.creates.push(text_file(d.join("text.md"), with_defs(item.trim(), &defs)));
    }
    plan.focus = Some(f.dir.clone());
    Ok(plan)
}

/// Turns a split list back into a Markdown list; links to items are pointed
/// to the list fragment (EDT-007, LIN-001).
pub fn plan_join_list(ws: &Workspace, id: FragmentId, lineage: Option<PathBuf>) -> PlanResult<Plan> {
    static PH: OnceLock<Regex> = OnceLock::new();
    let f = ws.get(id);
    let path = markdown_file(ws, id).ok_or("the fragment is not a split list")?;
    let text = read(&path)?;
    let ph = re(&PH, r#"<ul>\s*<li\s+data-dd-placeholder="subfragments"\s*/>\s*</ul>"#);
    if !ph.is_match(&text) {
        return Err("the fragment is not a split list".into());
    }
    let items: Vec<&crate::model::Fragment> = f.children.iter().map(|c| ws.get(*c)).collect();
    if items.is_empty() || items.iter().any(|i| i.item_type.as_deref() != Some("li") || !i.children.is_empty() || i.text.is_none()) {
        return Err("all subfragments must be list items".into());
    }
    let (body, own) = split_defs(&text);
    let mut def_sets: Vec<Vec<(String, String)>> = vec![own];
    let mut list = String::new();
    for i in &items {
        let (b, d) = split_defs(i.text.as_deref().unwrap_or(""));
        def_sets.push(d);
        let mut lines = b.trim().lines();
        list.push_str(&format!("- {}\n", lines.next().unwrap_or("")));
        for l in lines {
            list.push_str(&if l.trim().is_empty() { "\n".to_string() } else { format!("  {l}\n") });
        }
    }
    let refs: Vec<&[(String, String)]> = def_sets.iter().map(|d| d.as_slice()).collect();
    let defs = merge_defs(&refs)?;
    let new_body = ph.replace(&body, list.trim_end()).to_string();
    let urn = f.urn.clone().ok_or("the fragment has no URN")?;
    let ids: Vec<FragmentId> = f.children.clone();
    let mut plan = Plan { edits: redirect(ws, &ids, &urn, &ids.iter().copied().collect())?, ..Default::default() };
    plan.edits.retain(|e| e.path != path);
    plan.edits.push(replace_file(&path, &text, with_defs(&new_body, &defs)));
    plan.deletes.extend(items.iter().map(|i| i.dir.clone()));
    log(
        &mut plan,
        lineage,
        serde_json::json!({ "op": "join-list", "date": today(), "urns": items.iter().filter_map(|i| i.urn.clone()).collect::<Vec<_>>(), "alias": ws.alias_path(id), "successors": [urn] }),
    );
    plan.focus = Some(f.dir.clone());
    Ok(plan)
}

// ------------------------------------------------- templates / collections

/// A document template (SCH-005, SCH-006): a WorkingDir with `template.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateInfo {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Meta schema prefixes the template uses (e.g. `req`).
    #[serde(default)]
    pub schemas: Vec<String>,
    #[serde(default)]
    pub dir: PathBuf,
    /// Shipped with VisualDocDir (not project-specific).
    #[serde(default)]
    pub builtin: bool,
    /// Configuration folder the template comes from (SCH-008).
    #[serde(default)]
    pub origin: crate::config::Origin,
}

/// Templates in the subdirectories of `dir`.
pub fn list_templates(dir: &Path, builtin: bool) -> Vec<TemplateInfo> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<TemplateInfo> = entries
        .flatten()
        .filter_map(|e| {
            let d = e.path();
            let mut t: TemplateInfo = serde_json::from_str(&fs::read_to_string(d.join("template.json")).ok()?).ok()?;
            t.dir = d;
            t.builtin = builtin;
            t.origin = if builtin { crate::config::Origin::Builtin } else { crate::config::Origin::Project };
            Some(t)
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

const FLAKE_BEGIN: &str = "# vdd:documents:begin";
const FLAKE_END: &str = "# vdd:documents:end";

/// `flake.nix` of a new collection (STR-008); the documents between the
/// markers are maintained by VisualDocDir.
pub fn collection_flake(name: &str) -> String {
    const TEMPLATE: &str = r#"{
  description = "@NAME@ – DocDir collection";

  inputs = {
    # DocDir version supported by VisualDocDir (ENV-004).
    docdir.url = "github:sandroro/DocDir/@DOCDIR@";
    nixpkgs.follows = "docdir/nixpkgs";
    # Imported data (IMP-005), maintained by VisualDocDir.
    # vdd:imports:begin
    # vdd:imports:end
  };

  outputs = { self, nixpkgs, docdir, ... }@inputs:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs { inherit system; overlays = [ docdir.overlay ]; };
      dd = pkgs.docdir;
      wrapDir = dd.wrapDirFrom {
        basePath = ./.;
        url = "https://example.invalid/@NAME@/blob/${self.rev or "main"}";
      };

      # Further DocDir outputs used by VisualDocDir (CSV/XLSX lists, build annotations).
      extraStages = old: old // { stages = old.stages ++ [ "list" "log-annotations" ]; };

      @BEGIN@ (maintained by VisualDocDir)
      documents = {
      };
      @END@

      outputsOf = name: doc: [
        { name = "${name}-html"; value = doc.html; }
        { name = "${name}-pdf"; value = doc.pdf; }
      ];
    in
    {
      legacyPackages.${system}.doc = documents;
      packages.${system} = builtins.listToAttrs (builtins.concatLists (builtins.attrValues (builtins.mapAttrs outputsOf documents)));
    };
}
"#;
    TEMPLATE
        .replace("@NAME@", name)
        .replace("@DOCDIR@", crate::DOCDIR_COMMIT)
        .replace("@BEGIN@", FLAKE_BEGIN)
        .replace("@END@", FLAKE_END)
}

/// Lock file of new collections: DocDir and its nixpkgs as in VisualDocDir's
/// own `flake.lock` (tests/ops.rs keeps both in step), without the inputs
/// of the app and the dev shell.
const COLLECTION_LOCK: &str = include_str!("collection.flake.lock");

/// Creates a collection: a directory with `flake.nix` and `flake.lock` (STR-008).
pub fn plan_new_collection(dir: &Path, name: &str) -> PlanResult<Plan> {
    if dir.join("flake.nix").exists() {
        return Err(format!("{} already contains a flake.nix", dir.display()));
    }
    let mut plan = Plan::default();
    plan.creates.push(text_file(dir.join("flake.nix"), collection_flake(name)));
    // Same inputs as VisualDocDir's own flake: the lock pins DocDir and nixpkgs,
    // so builds need no lookup and work offline with a prepared store (ENV-001).
    plan.creates.push(text_file(dir.join("flake.lock"), lf_text(COLLECTION_LOCK)));
    plan.creates.push(text_file(dir.join(".gitignore"), "result*\n.vdd/build/\n".into()));
    plan.focus = Some(dir.to_path_buf());
    Ok(plan)
}

/// The nearest `flake.nix` with VisualDocDir markers at or above `dir`.
pub fn collection_of(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .map(|a| a.join("flake.nix"))
        .find(|f| fs::read_to_string(f).is_ok_and(|t| t.contains(FLAKE_BEGIN) && t.contains(FLAKE_END)))
}

/// Names of the documents in the `documents` set between the VisualDocDir
/// markers of a collection `flake.nix`; `None` without markers (STR-017).
/// Entries written by hand count as well, also multi-line ones and
/// `inherit`.
pub fn registered_documents(flake: &str) -> Option<Vec<String>> {
    let begin = flake.find(FLAKE_BEGIN)?;
    let end = flake[begin..].find(FLAKE_END)? + begin;
    // Skip the marker line itself: it contains the word `documents`.
    let block = &flake[begin..end];
    let block = &block[block.find('\n').map(|i| i + 1).unwrap_or(block.len())..];
    for (i, _) in block.match_indices("documents") {
        let before = block[..i].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '\'') {
            continue;
        }
        let rest = block[i + "documents".len()..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else { continue };
        let Some(body) = rest.trim_start().strip_prefix('{') else { continue };
        return Some(top_level_keys(body));
    }
    Some(Vec::new())
}

/// Attribute names at the top level of a Nix attribute set whose opening
/// brace precedes `body`; stops at the closing brace.
fn top_level_keys(body: &str) -> Vec<String> {
    let ident = |c: char| c.is_alphanumeric() || "_'-".contains(c);
    let b = body.as_bytes();
    let mut keys = Vec::new();
    let (mut i, mut depth, mut at_start) = (0usize, 0usize, true);
    while i < b.len() {
        let c = body[i..].chars().next().unwrap_or(' ');
        match c {
            '#' => {
                i = body[i..].find('\n').map(|n| i + n).unwrap_or(b.len());
                continue;
            }
            '/' if b.get(i + 1) == Some(&b'*') => {
                i = body[i + 2..].find("*/").map(|n| i + 2 + n + 2).unwrap_or(b.len());
                continue;
            }
            '"' => {
                let mut j = i + 1;
                let mut s = String::new();
                while j < b.len() && b[j] != b'"' {
                    if b[j] == b'\\' {
                        j += 1;
                    }
                    if let Some(ch) = body.get(j..).and_then(|r| r.chars().next()) {
                        s.push(ch);
                        j += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if depth == 0 && at_start {
                    keys.push(s);
                }
                at_start = false;
                i = j + 1;
                continue;
            }
            '\'' if b.get(i + 1) == Some(&b'\'') => {
                i = body[i + 2..].find("''").map(|n| i + 2 + n + 2).unwrap_or(b.len());
                at_start = false;
                continue;
            }
            '{' | '[' | '(' => {
                depth += 1;
                at_start = false;
            }
            '}' | ']' | ')' => {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            }
            ';' if depth == 0 => at_start = true,
            c if c.is_whitespace() => {}
            c if depth == 0 && at_start && ident(c) => {
                let len = body[i..].find(|c: char| !ident(c)).unwrap_or(body.len() - i);
                let word = &body[i..i + len];
                i += len;
                at_start = false;
                if word == "inherit" {
                    // `inherit a b;` or `inherit (set) a b;`
                    let stmt_end = body[i..].find(';').map(|n| i + n).unwrap_or(b.len());
                    let mut stmt = &body[i..stmt_end];
                    if let Some(rest) = stmt.trim_start().strip_prefix('(') {
                        stmt = rest.split_once(')').map(|(_, r)| r).unwrap_or("");
                    }
                    keys.extend(stmt.split_whitespace().map(|w| w.trim_matches('"').to_string()));
                    i = stmt_end;
                } else {
                    keys.push(word.to_string());
                }
                continue;
            }
            _ => at_start = false,
        }
        i += c.len_utf8();
    }
    keys
}

/// Whether a document can be built in its collection (STR-017).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Registration {
    /// The collection's `flake.nix`.
    pub flake: PathBuf,
    /// Attribute name the build uses (the document's alias).
    pub alias: String,
    /// The document is an entry of `documents`.
    pub registered: bool,
}

/// Registration of the document in `dir` with alias `alias`; `None` outside
/// a collection maintained by VisualDocDir and for imported documents
/// (they are built as imports, IMP-004).
pub fn registration(dir: &Path, alias: &str) -> Option<Registration> {
    if dir.components().any(|c| c.as_os_str() == ".vdd") {
        return None;
    }
    let flake = collection_of(dir)?;
    let registered = registered_documents(&fs::read_to_string(&flake).ok()?)?.iter().any(|k| k == alias);
    Some(Registration { flake, alias: alias.to_string(), registered })
}

/// A Nix attribute name: plain if it is an identifier, else quoted.
fn nix_attr(name: &str) -> String {
    const KEYWORDS: [&str; 10] = ["if", "then", "else", "assert", "with", "let", "in", "rec", "inherit", "or"];
    let plain = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "_'-".contains(c))
        && !KEYWORDS.contains(&name);
    if plain {
        name.to_string()
    } else {
        format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\"").replace("${", "\\${"))
    }
}

/// Adds the entry of the document `dir` (`alias`) to the `documents` set of
/// `flake` (text `text`, collection root `root`), with the meta schemas of
/// the prefixes `schemas`: the collection's own `schemas/<p>.meta.item.rnc`,
/// else the shipped one, which is then created.
fn register_entry(plan: &mut Plan, flake: &Path, text: &str, root: &Path, dir: &Path, alias: &str, schemas: &[String]) -> PlanResult<()> {
    let rel = dir.strip_prefix(root).unwrap_or(dir).to_string_lossy().replace('\\', "/");
    let mut files = Vec::new();
    for s in schemas {
        let file = format!("schemas/{s}.meta.item.rnc");
        let path = root.join(&file);
        let present = path.exists() || plan.creates.iter().any(|c| c.path == path);
        if !present {
            let Some(src) = crate::schema::builtin_schema(s) else { continue };
            plan.creates.push(text_file(path, src.to_string()));
        }
        if !files.contains(&file) {
            files.push(file);
        }
    }
    let schemas = if files.is_empty() {
        String::new()
    } else {
        format!(" schemas = [ {} ];", files.iter().map(|f| format!("./{f}")).collect::<Vec<_>>().join(" "))
    };
    let src = if rel.chars().all(|c| c.is_ascii_alphanumeric() || "/_.-+".contains(c)) && !rel.is_empty() {
        format!("./{rel}")
    } else {
        format!("(./. + \"/{}\")", rel.replace('\\', "\\\\").replace('"', "\\\"").replace("${", "\\${"))
    };
    let dname = alias.replace('\\', "\\\\").replace('"', "\\\"").replace("${", "\\${");
    let entry = format!(
        "        {} = dd.pipeline.env {{ dname = \"{dname}\"; src = wrapDir {src};{schemas} pipelineOverlays = [ extraStages ]; }};\n",
        nix_attr(alias)
    );
    let end = text.find(FLAKE_END).ok_or_else(|| format!("{} is not maintained by VisualDocDir", flake.display()))?;
    // Insert before the closing `};` of `documents`.
    let close = text[..end].rfind("};").ok_or("flake.nix: documents block not found")?;
    let line_start = text[..close].rfind('\n').map(|i| i + 1).unwrap_or(0);
    plan.edits.push(edit(flake, text, line_start, line_start, entry));
    Ok(())
}

/// Meta schema prefixes used in the fragments of `article` (e.g. `req` for
/// `req:status`), sorted.
fn schema_prefixes(ws: &Workspace, article: FragmentId) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in ws.walk(article) {
        for k in ws.get(id).meta.keys() {
            let Some((p, _)) = k.as_str().and_then(|k| k.split_once(':')) else { continue };
            if !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') && !out.iter().any(|x| x == p) {
                out.push(p.to_string());
            }
        }
    }
    out.sort();
    out
}

/// Registers a document that was copied into a collection (or created
/// without VisualDocDir) in the collection's `flake.nix`, so that DocDir
/// can build it (STR-017). The meta schemas it uses come along.
pub fn plan_register_document(ws: &Workspace, article: FragmentId) -> PlanResult<Plan> {
    let a = ws.get(article);
    let flake = collection_of(&a.dir).ok_or_else(|| format!("no collection (flake.nix maintained by VisualDocDir) above {}", a.dir.display()))?;
    let text = read(&flake)?;
    let known = registered_documents(&text).ok_or_else(|| format!("{} is not maintained by VisualDocDir", flake.display()))?;
    if known.contains(&a.alias) {
        return Err(format!("the document '{}' is already registered in the collection", a.alias));
    }
    let root = flake.parent().unwrap_or(&a.dir).to_path_buf();
    let schemas: Vec<String> = schema_prefixes(ws, article)
        .into_iter()
        .filter(|p| root.join(format!("schemas/{p}.meta.item.rnc")).exists() || crate::schema::builtin_schema(p).is_some())
        .collect();
    let mut plan = Plan::default();
    register_entry(&mut plan, &flake, &text, &root, &a.dir, &a.alias, &schemas)?;
    plan.focus = Some(a.dir.clone());
    Ok(plan)
}

/// Creates a new article from a template below `parent` (STR-008, SCH-005).
/// Inside a collection the article and its schemas are registered in the
/// collection's `flake.nix`.
pub fn plan_from_template(t: &TemplateInfo, parent: &Path, alias: &str, title: &str) -> PlanResult<Plan> {
    let alias = alias.trim();
    if alias.is_empty() || alias.contains(['/', '\\', ' ']) || alias.starts_with(['.', '@']) {
        return Err(format!("invalid alias '{alias}'"));
    }
    let dir = parent.join(alias);
    if dir.exists() {
        return Err(format!("'{}' already exists", dir.display()));
    }
    let mut plan = Plan::default();
    let date = today();
    let vars = [("title", title.trim()), ("alias", alias), ("date", date.as_str())];
    copy_tree(&t.dir, &dir, &mut plan, &vars, &|p| p.file_name().is_some_and(|n| n == "template.json"))?;
    if !t.dir.join("type.txt").exists() {
        plan.creates.push(text_file(dir.join("type.txt"), "article\n".into()));
    }
    if let Some(flake) = collection_of(parent) {
        let root = flake.parent().unwrap_or(parent).to_path_buf();
        let text = read(&flake)?;
        let schemas: Vec<String> = t.schemas.iter().filter(|s| crate::schema::builtin_schema(s).is_some()).cloned().collect();
        register_entry(&mut plan, &flake, &text, &root, &dir, alias, &schemas)?;
    }
    plan.focus = Some(dir);
    Ok(plan)
}

/// Saves a fragment with its subtree as a project template (SCH-006).
pub fn plan_save_template(ws: &Workspace, id: FragmentId, templates: &Path, name: &str, description: &str) -> PlanResult<Plan> {
    let f = ws.get(id);
    let dir = templates.join(alias_from_title(name));
    if dir.exists() {
        return Err(format!("'{}' already exists", dir.display()));
    }
    let mut plan = Plan::default();
    copy_tree(&f.dir, &dir, &mut plan, &[], &|_| false)?;
    // The heading of the root becomes the title of new documents.
    if let Some(c) = plan.creates.iter_mut().find(|c| c.path == dir.join("text.md")) {
        let text = c.text.clone().or_else(|| c.data.clone().and_then(|d| String::from_utf8(d).ok())).unwrap_or_default();
        if let Some(rest) = text.strip_prefix("# ") {
            let rest = rest.split_once('\n').map(|x| x.1).unwrap_or("");
            c.text = Some(format!("# {{{{title}}}}\n{rest}"));
            c.data = None;
        }
    }
    let mut schemas: Vec<String> = ws
        .walk(id)
        .iter()
        .flat_map(|x| ws.get(*x).meta.keys().filter_map(|k| k.as_str()?.split_once(':').map(|p| p.0.to_string())).collect::<Vec<_>>())
        .filter(|p| !p.starts_with('@') && crate::schema::builtin_schema(p).is_some())
        .collect();
    schemas.sort();
    schemas.dedup();
    let info = serde_json::json!({ "name": name.trim(), "description": description.trim(), "schemas": schemas });
    plan.creates.push(text_file(dir.join("template.json"), format!("{}\n", serde_json::to_string_pretty(&info).unwrap_or_default())));
    if !f.dir.join("type.txt").exists() {
        plan.creates.push(text_file(dir.join("type.txt"), "article\n".into()));
    }
    Ok(plan)
}

// ---------------------------------------------------------- fragment types

/// Text of a planned file (text or UTF-8 data).
fn created_text(c: &CreateFile) -> Option<String> {
    c.text.clone().or_else(|| c.data.clone().and_then(|d| String::from_utf8(d).ok()))
}

/// New fragment from a fragment type (SCH-009, STR-015). The type's files
/// and subfragments are copied with `{{title}}`, `{{alias}}` and `{{date}}`
/// replaced; its `meta.yaml` is merged with the fields entered (they win),
/// and every new fragment gets a fresh URN.
pub fn plan_insert_typed(
    ws: &Workspace,
    anchor: FragmentId,
    placement: Placement,
    content: &NewContent,
    alias: Option<&str>,
    fields: &BTreeMap<String, serde_json::Value>,
    ty: &crate::config::TypeInfo,
) -> PlanResult<Plan> {
    let mut plan = st::plan_insert_named(ws, anchor, placement, content, alias, Some(fields))?;
    let dir = plan.focus.clone().expect("insert sets focus");
    let dir_name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let bare = dir_name.trim_end_matches('!');
    let bare = match bare.split_once('_') {
        Some((p, rest)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => rest,
        _ => bare,
    };
    let title = match content {
        NewContent::Section { title } => title.trim().to_string(),
        _ => fields.get("shortText").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(),
    };
    let date = today();
    let vars = [("title", title.as_str()), ("alias", bare), ("date", date.as_str())];
    let mut typed = Plan::default();
    let root = ty.dir.clone();
    copy_tree_with(&ty.dir, &dir, &mut typed, &vars, &|p| p.parent() == Some(root.as_path()) && p.file_name().is_some_and(|n| n == crate::config::TYPE_FILE), &[])?;
    let user_text = matches!(content, NewContent::Text { markdown, .. } if !markdown.trim().is_empty());
    for c in typed.creates {
        let in_root = c.path.parent() == Some(dir.as_path());
        let file = c.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut c = c;
        if in_root && file == "name.txt" {
            continue;
        }
        // Text as text: editors without binary file creation (LSP clients) can apply it.
        if c.text.is_none() {
            if let Some(t) = created_text(&c) {
                c = text_file(c.path, t);
            }
        }
        if file == "meta.yaml" {
            // Saved types write `date: "{{date}}"` (valid YAML); the copy gets a plain date.
            if let Some(text) = created_text(&c) {
                c = text_file(c.path, text.replace(&format!("date: \"{date}\""), &format!("date: {date}")));
            }
        }
        if in_root && file == "meta.yaml" {
            let mut f = fields.clone();
            f.insert("date".into(), serde_json::Value::String(date.clone()));
            let text = created_text(&c).unwrap_or_default();
            // `date` first, as in every new fragment.
            let text = if text.lines().any(|l| l.starts_with("date:")) { text } else { format!("date: {date}\n{text}") };
            c = text_file(c.path, lf_text(&set_yaml_fields(&text, &f)));
        } else if in_root && file == "text.md" {
            if user_text {
                continue;
            }
            let text = created_text(&c).unwrap_or_default();
            if matches!(content, NewContent::Section { .. }) && !text.starts_with("# ") {
                c = text_file(c.path, lf_text(&format!("# {title}\n\n{}", text.trim_start())));
            }
        }
        match plan.creates.iter_mut().find(|x| x.path == c.path) {
            Some(x) => *x = c,
            None => plan.creates.push(c),
        }
    }
    // Subfragments of the type need no name.txt: each gets a fresh URN.
    let mut dirs: Vec<PathBuf> = Vec::new();
    for c in &plan.creates {
        let mut d = c.path.parent();
        while let Some(x) = d {
            if x == dir || !x.starts_with(&dir) {
                break;
            }
            if !dirs.contains(&x.to_path_buf()) {
                dirs.push(x.to_path_buf());
            }
            d = x.parent();
        }
    }
    for d in dirs {
        let hidden = d.strip_prefix(&dir).map(|r| r.components().any(|c| c.as_os_str().to_string_lossy().starts_with(['.', '@']))).unwrap_or(true);
        if !hidden && !plan.creates.iter().any(|c| c.path == d.join("name.txt")) {
            plan.creates.push(text_file(d.join("name.txt"), format!("{}\n", crate::new_urn())));
        }
    }
    Ok(plan)
}

/// Saves a fragment with its subtree as a fragment type (SCH-009). URNs are
/// not copied (every new fragment gets its own); the heading becomes
/// `{{title}}`, dates `{{date}}`, and the meta fields of the fragment are
/// asked for in the create dialog.
pub fn plan_save_type(ws: &Workspace, id: FragmentId, types: &Path, name: &str, description: &str) -> PlanResult<Plan> {
    let f = ws.get(id);
    if name.trim().is_empty() {
        return Err("the type needs a name".into());
    }
    let dir = types.join(alias_from_title(name));
    if dir.exists() {
        return Err(format!("'{}' already exists", dir.display()));
    }
    let mut plan = Plan::default();
    copy_tree_with(&f.dir, &dir, &mut plan, &[], &|p| p.file_name().is_some_and(|n| n == "name.txt"), &[])?;
    let mut section = false;
    for c in plan.creates.iter_mut() {
        let file = c.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let Some(text) = created_text(c) else { continue };
        let new = if file == "meta.yaml" {
            text.lines().map(|l| if l.starts_with("date:") { "date: \"{{date}}\"".to_string() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n"
        } else if file == "text.md" && c.path.parent() == Some(dir.as_path()) && text.starts_with("# ") {
            section = true;
            let rest = text.split_once('\n').map(|x| x.1).unwrap_or("");
            format!("# {{{{title}}}}\n{rest}")
        } else {
            continue;
        };
        *c = text_file(c.path.clone(), new);
    }
    let ask: Vec<String> = f.meta.keys().filter_map(|k| k.as_str()).filter(|k| *k != "date").map(str::to_string).collect();
    let info = serde_json::json!({
        "name": name.trim(),
        "description": description.trim(),
        "kind": if section { "section" } else { "text" },
        "ask": ask,
    });
    plan.creates.push(text_file(dir.join(crate::config::TYPE_FILE), format!("{}\n", serde_json::to_string_pretty(&info).unwrap_or_default())));
    plan.focus = Some(f.dir.clone());
    Ok(plan)
}

// ---------------------------------------------------------------- lineage

/// Successor URNs of fragments that no longer exist, from lineage logs
/// (`.vdd/lineage.jsonl`), for re-pointing broken links (LIN-003).
pub fn lineage_successors(log: &str) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for line in log.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let strings = |k: &str| -> Vec<String> {
            v.get(k).and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default()
        };
        let succ = strings("successors");
        if succ.is_empty() {
            continue;
        }
        for urn in strings("urns") {
            let e = out.entry(urn).or_default();
            for s in &succ {
                if !e.contains(s) {
                    e.push(s.clone());
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_fields_are_set_and_removed() {
        let old = "date: 2026-01-01\n# comment\nview:\n  - a\n  - b\nreq:status: draft\n";
        let mut f = BTreeMap::new();
        f.insert("req:status".to_string(), serde_json::json!("approved"));
        f.insert("view".to_string(), serde_json::json!(null));
        f.insert("shortText".to_string(), serde_json::json!("Hallo: Welt"));
        f.insert("req:priority".to_string(), serde_json::json!(["must"]));
        let new = set_yaml_fields(old, &f);
        assert_eq!(new, "date: 2026-01-01\n# comment\nreq:status: approved\nreq:priority:\n  - must\nshortText: \"Hallo: Welt\"\n");
    }

    #[test]
    fn csv_round_trip() {
        let cells = csv_cells(r#"a,"b, c","say ""hi""",d"#);
        assert_eq!(cells, vec!["a", "b, c", "say \"hi\"", "d"]);
        assert_eq!(csv_line(&cells), r#"a,"b, c","say ""hi""",d"#);
        let (h, rows, cap) = crate::table_check::parse_csv("H1,H2\nA,B\nC,D\n,\nCaption,\n");
        assert_eq!((h.len(), rows.len(), cap.as_deref()), (2, 2, Some("Caption")));
        let (_, rows, cap) = crate::table_check::parse_csv("H1,H2\nA,B\n\nCaption\n");
        assert_eq!((rows.len(), cap.as_deref()), (1, Some("Caption")));
        let (h, rows, _) = parse_md_table("| A | B \\| C |\n|---|:-:|\n| 1 | 2 |\n").unwrap();
        assert_eq!(h, vec!["A", "B | C"]);
        assert_eq!(rows, vec![vec!["1".to_string(), "2".to_string()]]);
        assert!(parse_md_table("Text\n| A |\n").is_none());
    }

    #[test]
    fn definitions_follow_their_usage() {
        let defs = vec![("A".to_string(), "dd:urn:uuid:1".to_string()), ("B".to_string(), "dd:urn:uuid:2".to_string())];
        assert_eq!(with_defs("See [][A].", &defs), "See [][A].\n\n[A]: dd:urn:uuid:1\n");
        assert!(merge_defs(&[&defs, &[("a".to_string(), "dd:urn:uuid:3".to_string())]]).is_err());
    }

    #[test]
    fn successors_from_lineage() {
        let log = "{\"op\":\"delete\",\"urns\":[\"u1\",\"u2\"],\"successors\":[\"s\"]}\n{\"op\":\"widen-ids\"}\n";
        let s = lineage_successors(log);
        assert_eq!(s["u1"], vec!["s"]);
        assert!(!s.contains_key("x"));
    }

    #[test]
    fn flake_has_markers() {
        let f = collection_flake("Demo");
        assert!(f.contains(FLAKE_BEGIN) && f.contains(FLAKE_END) && f.contains(crate::DOCDIR_COMMIT));
    }
}

#[cfg(test)]
mod json_tests {
    use super::*;

    #[test]
    fn json_fields_keep_their_order() {
        let old = "{\n  \"date\": \"2019-01-01\",\n  \"view\": [\"a\"],\n  \"shortText\": \"x\"\n}\n";
        let mut f = BTreeMap::new();
        f.insert("view".to_string(), serde_json::Value::Null);
        f.insert("shortText".to_string(), serde_json::json!("y"));
        f.insert("req:status".to_string(), serde_json::json!("draft"));
        let new = set_json_fields(old, &f).unwrap();
        assert_eq!(new, "{\n  \"date\": \"2019-01-01\",\n  \"shortText\": \"y\",\n  \"req:status\": \"draft\"\n}\n");
        assert!(set_json_fields("[1]", &f).is_err());
    }
}
