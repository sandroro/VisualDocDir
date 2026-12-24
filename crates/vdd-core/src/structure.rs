//! Structure operations: insert, move and delete fragments (STR-001,
//! STR-002, STR-004, DEL-001 … DEL-003).
//!
//! Operations are *planned* here and executed by the host, so that editors
//! can apply them with their own file APIs (and undo). A plan never changes
//! the URN of an existing fragment (STR-003).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::links::Pos;
use crate::model::FragmentId;
use crate::workspace::{LinkKind, LinkRef, Workspace};

/// Where to insert relative to an anchor fragment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Placement {
    Before,
    After,
    FirstChild,
    LastChild,
}

/// Content of a new fragment.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum NewContent {
    /// Section with heading.
    Section { title: String },
    /// Markdown text without heading, optionally with relations
    /// (`relations.list` lines, e.g. for trace table placeholders).
    Text {
        markdown: String,
        #[serde(default)]
        relations: Vec<String>,
    },
    /// Figure with caption and an image (`object.<ext>`) as subfragment.
    Figure {
        caption: String,
        ext: String,
        #[serde(with = "crate::b64")]
        data: Vec<u8>,
    },
    /// Image without caption.
    Image {
        ext: String,
        #[serde(with = "crate::b64")]
        data: Vec<u8>,
    },
    /// Diagram source ([`crate::objects`]), as figure when a
    /// caption is given (EDT-008).
    Diagram {
        ext: String,
        source: String,
        #[serde(default)]
        caption: String,
    },
    /// CSV table (`text.csv`), EDT-006.
    Table { csv: String },
}

/// A file to create.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateFile {
    pub path: PathBuf,
    /// UTF-8 text (always LF) …
    pub text: Option<String>,
    /// … or binary content (base64 in JSON).
    #[serde(with = "crate::b64::option", default)]
    pub data: Option<Vec<u8>>,
}

/// A text replacement in an existing file.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextEdit {
    pub path: PathBuf,
    pub start: Pos,
    pub end: Pos,
    pub new_text: String,
}

/// File system changes of one structure operation, executed in this order:
/// edits, renames, creates, deletes.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Plan {
    pub edits: Vec<TextEdit>,
    pub renames: Vec<(PathBuf, PathBuf)>,
    pub creates: Vec<CreateFile>,
    /// Directories (recursively) or files to delete.
    pub deletes: Vec<PathBuf>,
    /// Lines to append to the lineage log (LIN-001), JSON objects.
    pub lineage: Vec<String>,
    /// Lineage log file.
    pub lineage_file: Option<PathBuf>,
    /// Directory of the fragment to focus afterwards.
    pub focus: Option<PathBuf>,
    /// The sort prefixes of a level ran out of digits (STR-002): the editor
    /// asks whether to widen them (see [`PrefixChoice`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefix_choice: Option<PrefixChoice>,
}

/// A new fragment behind the largest prefix of its width (`90_…`): use the
/// room left (`95_…`) or give every sibling one more digit (`010_` …
/// `090_`, new `100_…`) via `git mv` (STR-002). URNs and links stay.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PrefixChoice {
    /// Directory of the level.
    pub level: PathBuf,
    /// New directory the plan uses in the room left; `None` when no room is
    /// left and the plan already renames (the editor only confirms).
    pub gap: Option<PathBuf>,
    /// New directory with widened prefixes.
    pub widened: PathBuf,
    /// Renames of the siblings for the widened prefixes (already in the
    /// plan when `gap` is `None`).
    pub renames: Vec<(PathBuf, PathBuf)>,
}

/// The plan with widened prefixes instead of the room left (STR-002): the
/// new directory moves from `gap` to `widened`, the siblings are renamed
/// first (the ones the plan renames anyway keep their rename).
pub fn plan_widened(plan: &Plan) -> PlanResult<Plan> {
    let c = plan.prefix_choice.as_ref().ok_or("the plan has no prefix choice")?;
    let gap = c.gap.as_ref().ok_or("the plan widens the prefixes already")?;
    let re = |x: &PathBuf| match x.strip_prefix(gap) {
        Ok(rest) if rest.as_os_str().is_empty() => c.widened.clone(),
        Ok(rest) => c.widened.join(rest),
        Err(_) => x.clone(),
    };
    let mut p = plan.clone();
    p.prefix_choice = None;
    for e in &mut p.edits {
        e.path = re(&e.path);
    }
    for c in &mut p.creates {
        c.path = re(&c.path);
    }
    for r in &mut p.renames {
        r.1 = re(&r.1);
    }
    p.deletes = p.deletes.iter().map(re).collect();
    p.focus = p.focus.as_ref().map(re);
    let mut renames: Vec<(PathBuf, PathBuf)> = c.renames.iter().filter(|(from, _)| !p.renames.iter().any(|(f, _)| f == from)).cloned().collect();
    renames.append(&mut p.renames);
    p.renames = renames;
    Ok(p)
}

/// What to do with a link pointing into a deleted subtree (DEL-001).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum Resolution {
    /// Point the link to another fragment.
    Update { urn: String },
    /// Leave the link as is (it will be reported as unresolved).
    Break,
    /// Remove the link; link text stays as plain text.
    Remove,
}

/// Identifies a link occurrence stably across reloads: file and position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkId {
    pub path: PathBuf,
    pub byte: usize,
}

/// A link affected by deleting a subtree.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Impact {
    pub id: LinkId,
    pub kind: LinkKind,
    /// Fragment containing the link.
    pub from: FragmentId,
    /// Fragment in the deleted subtree the link points to.
    pub to: FragmentId,
    pub rel: Option<String>,
}

/// Errors are messages for the user.
pub type PlanResult<T> = Result<T, String>;

// ------------------------------------------------------------------ naming

/// Alias from a title (STR-002): CamelCase of the words, ASCII only,
/// umlauts transliterated, at most 24 characters at a word boundary.
pub fn alias_from_title(title: &str) -> String {
    let mut out = String::new();
    for word in title.split(|c: char| !c.is_alphanumeric()) {
        if word.is_empty() {
            continue;
        }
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
        let mut chars = w.chars();
        let cap = match chars.next() {
            Some(f) => f.to_ascii_uppercase().to_string() + chars.as_str(),
            None => continue,
        };
        if !out.is_empty() && out.len() + cap.len() > 24 {
            break;
        }
        out.push_str(&cap);
    }
    if out.is_empty() {
        "Neu".into()
    } else {
        out.chars().take(24).collect()
    }
}

/// Today's date (UTC) as `YYYY-MM-DD`, for `meta.yaml`.
pub fn today() -> String {
    now_utc()[..10].to_string()
}

/// Date and time (UTC) as `YYYY-MM-DDThh:mm:ssZ`.
pub(crate) fn now_utc() -> String {
    utc(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0))
}

pub(crate) fn utc(secs: u64) -> String {
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let s = secs % 86_400;
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

/// Sort prefix of a directory name (`20_Intro` → (20, 2)).
pub(crate) fn prefix_of(dir_name: &str) -> Option<(u64, usize)> {
    let (p, _) = dir_name.split_once('_')?;
    if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((p.parse().ok()?, p.len()))
}

/// `STR-010!` → ("STR-", 10, 3, "!").
pub(crate) fn numbered_alias(dir_name: &str) -> Option<(String, u64, usize, String)> {
    let bang = if dir_name.ends_with('!') { "!" } else { "" };
    let core = dir_name.trim_end_matches('!');
    let digits = core.chars().rev().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 || digits == core.len() {
        return None;
    }
    let (stem, num) = core.split_at(core.len() - digits);
    Some((stem.to_string(), num.parse().ok()?, digits, bang.to_string()))
}

/// How siblings on one level are named.
pub(crate) enum Scheme {
    /// `10_Alias`: numeric sort prefixes with this width.
    Prefixed { width: usize, step: u64 },
    /// `STR-001!`: numbered aliases, sorted by name.
    Numbered { stem: String, width: usize, bang: String, next: u64 },
    /// Plain aliases, sorted by name.
    Plain,
}

pub(crate) fn scheme(ws: &Workspace, siblings: &[FragmentId]) -> Scheme {
    let names: Vec<&str> = siblings.iter().map(|s| ws.get(*s).dir_name.as_str()).collect();
    let prefixes: Vec<(u64, usize)> = names.iter().filter_map(|n| prefix_of(n)).collect();
    let numbered: Vec<_> = names.iter().filter_map(|n| numbered_alias(n)).collect();
    // Mixed levels (e.g. `00_Intro` + `SN-01!` … `SN-25!`): the majority decides.
    if (!prefixes.is_empty() && prefixes.len() >= numbered.len()) || names.is_empty() {
        let width = prefixes.iter().map(|p| p.1).max().unwrap_or(2).max(2);
        let mut diffs: Vec<u64> = prefixes.windows(2).map(|w| w[1].0.saturating_sub(w[0].0)).filter(|d| *d > 0).collect();
        diffs.sort_unstable();
        let step = diffs.get(diffs.len() / 2).copied().unwrap_or(10).clamp(1, 10);
        return Scheme::Prefixed { width, step: if step < 10 && prefixes.len() < 2 { 10 } else { step } };
    }
    if numbered.len() * 2 >= names.len() {
        let (stem, _, width, bang) = numbered[0].clone();
        let next = numbered.iter().filter(|n| n.0 == stem).map(|n| n.1).max().unwrap_or(0) + 1;
        return Scheme::Numbered { stem, width, bang, next };
    }
    Scheme::Plain
}

/// Aliases in use on a level (directory names without prefix and `!`).
pub(crate) fn sibling_aliases(ws: &Workspace, siblings: &[FragmentId]) -> HashSet<String> {
    siblings.iter().map(|s| ws.get(*s).alias.clone()).collect()
}

pub(crate) fn unique_alias(base: &str, taken: &HashSet<String>) -> String {
    if !taken.contains(base) {
        return base.to_string();
    }
    (2..).map(|i| format!("{base}{i}")).find(|a| !taken.contains(a)).unwrap()
}

/// Parent and index in its children where a new fragment goes.
pub(crate) fn target_slot(ws: &Workspace, anchor: FragmentId, placement: Placement) -> PlanResult<(FragmentId, usize)> {
    let a = ws.get(anchor);
    match placement {
        Placement::FirstChild => Ok((anchor, 0)),
        Placement::LastChild => Ok((anchor, a.children.len())),
        Placement::Before | Placement::After => {
            let parent = a.parent.ok_or("the document root has no siblings")?;
            let idx = ws.get(parent).children.iter().position(|c| *c == anchor).unwrap_or(0);
            Ok((parent, if placement == Placement::After { idx + 1 } else { idx }))
        }
    }
}

/// Directory name for a new fragment at `slot` among `siblings`; may plan
/// renames of siblings when no free sort prefix is left.
pub(crate) fn new_dir_name(
    ws: &Workspace,
    siblings: &[FragmentId],
    slot: usize,
    alias: &str,
    plan: &mut Plan,
) -> String {
    let taken = sibling_aliases(ws, siblings);
    match scheme(ws, siblings) {
        Scheme::Numbered { stem, width, bang, next } => format!("{stem}{next:0width$}{bang}"),
        Scheme::Plain => unique_alias(alias, &taken),
        Scheme::Prefixed { width, step } => {
            let alias = unique_alias(alias, &taken);
            let num = |i: usize| prefix_of(&ws.get(siblings[i]).dir_name).map(|p| p.0);
            let prev = (0..slot).rev().find_map(num);
            let next = (slot..siblings.len()).find_map(num);
            // DocDir sorts by byte order: a prefix with more digits than its
            // siblings (`100_` after `90_`) would sort before them. Behind the
            // last one, use the room up to the largest number of this width
            // (`90_` → `95_` → `97_` …); only when it is used up, renumber.
            let max = 10u64.saturating_pow(width as u32) - 1;
            let candidate = match (prev, next) {
                (None, None) => Some(step),
                (Some(p), None) if p + step <= max => Some(p + step),
                (Some(p), None) if p < max => Some(p + (max + 1 - p) / 2),
                (None, Some(n)) if n > 1 => Some(n / 2),
                (Some(p), Some(n)) if n > p + 1 => Some(p + (n - p) / 2),
                _ => None,
            };
            let level = siblings.first().and_then(|s| ws.get(*s).dir.parent().map(Path::to_path_buf)).unwrap_or_default();
            // Behind the largest prefix of this width: offer one more digit.
            if let (Some(p), None) = (prev, next) {
                if p + step > max {
                    let wide = width + 1;
                    let renames: Vec<(PathBuf, PathBuf)> = siblings
                        .iter()
                        .filter_map(|s| {
                            let f = ws.get(*s);
                            let (n, _) = prefix_of(&f.dir_name)?;
                            let rest = f.dir_name.split_once('_')?.1;
                            let new = format!("{n:0wide$}_{rest}");
                            (new != f.dir_name).then(|| (f.dir.clone(), f.dir.with_file_name(new)))
                        })
                        .collect();
                    // Next multiple of the step: 90_ → 100_, also 99_ → 100_.
                    let widened = format!("{:0wide$}_{alias}", (p / step + 1) * step);
                    let gap = candidate.map(|n| format!("{n:0width$}_{alias}"));
                    if gap.is_none() {
                        plan.renames.extend(renames.iter().cloned());
                    }
                    plan.prefix_choice = Some(PrefixChoice { gap: gap.as_ref().map(|g| level.join(g)), widened: level.join(&widened), renames, level });
                    return gap.unwrap_or(widened);
                }
            }
            match candidate {
                Some(n) => format!("{n:0width$}_{alias}"),
                None => {
                    // No gap: renumber this level in steps of 10 (rare, STR-002).
                    let width = width.max(((siblings.len() as u64 + 1) * 10).to_string().len());
                    let mut k = 0;
                    for (i, s) in siblings.iter().enumerate() {
                        if i == slot {
                            k += 1;
                        }
                        let f = ws.get(*s);
                        let rest = f.dir_name.split_once('_').map(|x| x.1).unwrap_or(&f.dir_name);
                        let new = format!("{:0width$}_{rest}", (k + 1) * 10);
                        if new != f.dir_name {
                            plan.renames.push((f.dir.clone(), f.dir.with_file_name(&new)));
                        }
                        k += 1;
                    }
                    let name = format!("{:0width$}_{alias}", (slot + 1) * 10);
                    // No room at all: the editor confirms the renames.
                    plan.prefix_choice = Some(PrefixChoice { gap: None, widened: level.join(&name), renames: plan.renames.clone(), level });
                    name
                }
            }
        }
    }
}

// ------------------------------------------------------------------ insert

pub(crate) fn meta_yaml(extra: &[(String, String)]) -> String {
    let mut s = format!("date: {}\n", today());
    for (k, v) in extra {
        s.push_str(&format!("{k}: {v}\n"));
    }
    s
}

pub(crate) fn text_file(path: PathBuf, text: String) -> CreateFile {
    CreateFile { path, text: Some(text), data: None }
}

/// Meta fields inherited from the previous sibling (e.g. requirement lists).
fn inherited_meta(ws: &Workspace, siblings: &[FragmentId], slot: usize) -> Vec<(String, String)> {
    let Some(prev) = slot.checked_sub(1).and_then(|i| siblings.get(i)).or_else(|| siblings.first()) else {
        return Vec::new();
    };
    let f = ws.get(*prev);
    let mut out = Vec::new();
    if let Some(t) = f.meta_str("type") {
        out.push(("type".to_string(), t.to_string()));
    }
    if f.meta_str("req:status").is_some() {
        out.push(("req:status".to_string(), "draft".to_string()));
    }
    out
}

/// Meta fields a new fragment gets by default, as in its neighbour (STR-015):
/// the fields of the previous sibling (values only where they are taken
/// over, see `inherited_meta`), `shortText` on numbered levels.
pub fn neighbour_fields(ws: &Workspace, anchor: FragmentId, placement: Placement) -> PlanResult<Vec<(String, serde_json::Value)>> {
    let (parent, slot) = target_slot(ws, anchor, placement)?;
    let siblings = ws.get(parent).children.clone();
    let inherited = inherited_meta(ws, &siblings, slot);
    let mut out: Vec<(String, serde_json::Value)> = Vec::new();
    if let Some(prev) = slot.checked_sub(1).and_then(|i| siblings.get(i)).or_else(|| siblings.first()) {
        for (k, v) in &ws.get(*prev).meta {
            let Some(k) = k.as_str() else { continue };
            if k == "date" || matches!(v, serde_yaml::Value::Mapping(_)) {
                continue;
            }
            let value = inherited.iter().find(|(x, _)| x == k).map(|(_, v)| serde_json::Value::String(v.clone())).unwrap_or(serde_json::Value::Null);
            out.push((k.to_string(), value));
        }
    }
    if matches!(scheme(ws, &siblings), Scheme::Numbered { .. }) && !out.iter().any(|(k, _)| k == "shortText") {
        out.push(("shortText".into(), serde_json::Value::Null));
    }
    Ok(out)
}

/// The ID a new fragment gets on a numbered level (`STR-015`, without `!`).
pub fn suggested_id(ws: &Workspace, anchor: FragmentId, placement: Placement) -> PlanResult<Option<String>> {
    let (parent, _) = target_slot(ws, anchor, placement)?;
    Ok(match scheme(ws, &ws.get(parent).children) {
        Scheme::Numbered { stem, width, next, .. } => Some(format!("{stem}{next:0width$}")),
        _ => None,
    })
}

/// Plans a new fragment (STR-001, STR-004).
pub fn plan_insert(ws: &Workspace, anchor: FragmentId, placement: Placement, content: &NewContent) -> PlanResult<Plan> {
    plan_insert_named(ws, anchor, placement, content, None, None)
}

/// Checks a name (alias) entered for a new fragment.
pub(crate) fn check_alias(alias: &str) -> PlanResult<()> {
    if alias.is_empty() || alias.contains(['/', '\\', ' ', ':']) || alias.starts_with(['.', '@']) {
        return Err(format!("invalid alias '{alias}'"));
    }
    Ok(())
}

/// Plans a new fragment with a name and meta data chosen in the create
/// dialog (STR-015): `alias` replaces the alias derived from the title (on
/// numbered levels the ID), `meta` replaces the fields taken from the
/// neighbour (`date` is always set; empty values are left out).
pub fn plan_insert_named(
    ws: &Workspace,
    anchor: FragmentId,
    placement: Placement,
    content: &NewContent,
    alias: Option<&str>,
    meta: Option<&BTreeMap<String, serde_json::Value>>,
) -> PlanResult<Plan> {
    let (parent, slot) = target_slot(ws, anchor, placement)?;
    let siblings = ws.get(parent).children.clone();
    let mut plan = Plan::default();
    let parent_dir = ws.get(parent).dir.clone();

    let title = match content {
        NewContent::Section { title } => title.clone(),
        NewContent::Text { markdown, .. } => markdown.lines().next().unwrap_or("").to_string(),
        NewContent::Figure { caption, .. } => caption.clone(),
        NewContent::Image { .. } => "Bild".to_string(),
        NewContent::Diagram { caption, .. } if !caption.trim().is_empty() => caption.clone(),
        NewContent::Diagram { .. } => "Diagramm".to_string(),
        NewContent::Table { .. } => "Tabelle".to_string(),
    };
    // An empty text gets its name from the short title entered (STR-015).
    let title = match meta.and_then(|m| m.get("shortText")).and_then(|v| v.as_str()) {
        Some(short) if title.trim().is_empty() => short.trim().to_string(),
        _ => title,
    };
    if let Scheme::Numbered { stem, width, next, .. } = scheme(ws, &siblings) {
        if next.to_string().len() > width {
            return Err(format!(
                "ID width exhausted: {stem}{next} would sort before {stem}{:0width$}; widen the IDs of this level first (menu: Widen IDs)",
                10u64.pow(width as u32 - 1),
            ));
        }
    }
    // New names follow the naming style of the document (STR-013).
    let derived = crate::alias_style::alias_in_style(&title, crate::alias_style::style_for(ws, parent));
    let chosen = alias.map(str::trim).filter(|a| !a.is_empty());
    let name = match chosen {
        None => new_dir_name(ws, &siblings, slot, &derived, &mut plan),
        Some(a) => {
            let a = a.trim_end_matches('!');
            check_alias(a)?;
            if sibling_aliases(ws, &siblings).contains(a) {
                return Err(format!("the name '{a}' is already used on this level"));
            }
            match scheme(ws, &siblings) {
                Scheme::Numbered { bang, .. } => format!("{a}{bang}"),
                _ => new_dir_name(ws, &siblings, slot, a, &mut plan),
            }
        }
    };
    let dir = parent_dir.join(&name);
    let meta_text = match meta {
        Some(fields) => crate::ops::set_yaml_fields(&meta_yaml(&[]), fields),
        None => {
            let mut meta = inherited_meta(ws, &siblings, slot);
            if matches!(scheme(ws, &siblings), Scheme::Numbered { .. }) && !title.is_empty() && !matches!(content, NewContent::Section { .. }) {
                meta.push(("shortText".into(), yaml_scalar(&title)));
            }
            meta_yaml(&meta)
        }
    };

    plan.creates.push(text_file(dir.join("name.txt"), format!("{}\n", crate::new_urn())));
    match content {
        NewContent::Section { title } => {
            plan.creates.push(text_file(dir.join("meta.yaml"), meta_text.clone()));
            plan.creates.push(text_file(dir.join("text.md"), format!("# {}\n", title.trim())));
        }
        NewContent::Text { markdown, relations } => {
            if !relations.is_empty() {
                plan.creates.push(text_file(dir.join("relations.list"), format!("{}\n", relations.join("\n"))));
            }
            plan.creates.push(text_file(dir.join("meta.yaml"), meta_text.clone()));
            let body = if markdown.trim().is_empty() { "…".to_string() } else { markdown.trim_end().to_string() };
            plan.creates.push(text_file(dir.join("text.md"), format!("{body}\n")));
        }
        NewContent::Figure { caption, ext, data } => {
            plan.creates.push(text_file(dir.join("meta.yaml"), meta_yaml(&[])));
            plan.creates.push(text_file(dir.join("type.txt"), "figure\n".into()));
            plan.creates.push(text_file(dir.join("text.txt"), format!("<figcaption>{}</figcaption>\n", html_escape(caption.trim()))));
            add_object(&mut plan, &dir.join("Img"), ext, data)?;
        }
        NewContent::Image { ext, data } => {
            plan.creates.push(text_file(dir.join("meta.yaml"), meta_yaml(&[])));
            plan.creates.push(CreateFile { path: dir.join(object_name(ext)?), text: None, data: Some(data.clone()) });
        }
        NewContent::Diagram { ext, source, caption } => {
            let file = object_name(ext)?;
            plan.creates.push(text_file(dir.join("meta.yaml"), meta_yaml(&[])));
            if caption.trim().is_empty() {
                plan.creates.push(text_file(dir.join(file), lf_text(source)));
            } else {
                let img = dir.join("Img");
                plan.creates.push(text_file(dir.join("type.txt"), "figure\n".into()));
                plan.creates.push(text_file(dir.join("text.txt"), format!("<figcaption>{}</figcaption>\n", html_escape(caption.trim()))));
                plan.creates.push(text_file(img.join("name.txt"), format!("{}\n", crate::new_urn())));
                plan.creates.push(text_file(img.join("meta.yaml"), meta_yaml(&[])));
                plan.creates.push(text_file(img.join(file), lf_text(source)));
            }
        }
        NewContent::Table { csv } => {
            plan.creates.push(text_file(dir.join("meta.yaml"), meta_text.clone()));
            plan.creates.push(text_file(dir.join("text.csv"), lf_text(csv)));
        }
    }
    plan.focus = Some(dir);
    Ok(plan)
}

/// Text with LF line endings and a final newline (NFR-004).
pub(crate) fn lf_text(s: &str) -> String {
    let mut t = s.replace("\r\n", "\n");
    if !t.ends_with('\n') {
        t.push('\n');
    }
    t
}

pub(crate) fn object_name(ext: &str) -> PlanResult<String> {
    match crate::objects::by_file(ext) {
        Some(o) => Ok(format!("object.{}", o.ext)),
        None => Err(format!("unsupported image format: {}", ext.to_ascii_lowercase())),
    }
}

fn add_object(plan: &mut Plan, dir: &Path, ext: &str, data: &[u8]) -> PlanResult<()> {
    plan.creates.push(text_file(dir.join("name.txt"), format!("{}\n", crate::new_urn())));
    plan.creates.push(text_file(dir.join("meta.yaml"), meta_yaml(&[])));
    plan.creates.push(CreateFile { path: dir.join(object_name(ext)?), text: None, data: Some(data.to_vec()) });
    Ok(())
}

pub(crate) fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub(crate) fn yaml_scalar(s: &str) -> String {
    let s = s.trim();
    if s.is_empty() || s.contains([':', '#', '"', '\'', '[', ']', '{', '}', ',', '&', '*', '!', '|', '>', '%', '@', '`']) || s.starts_with(['-', '?']) {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        s.to_string()
    }
}

/// Widens the numbered IDs of the level of `member` by one digit
/// (`SN-99!` → `SN-099!`) so that `SN-100!` sorts correctly. Only the
/// directories are renamed (URNs and links stay); the renaming is logged.
pub fn plan_widen_ids(ws: &Workspace, member: FragmentId, lineage_file: Option<PathBuf>) -> PlanResult<Plan> {
    let parent = ws.get(member).parent.ok_or("the document root has no IDs")?;
    let siblings = ws.get(parent).children.clone();
    let Scheme::Numbered { stem, .. } = scheme(ws, &siblings) else {
        return Err("this level does not use numbered IDs".into());
    };
    let numbered: Vec<(FragmentId, (String, u64, usize, String))> = siblings
        .iter()
        .filter_map(|s| Some((*s, numbered_alias(&ws.get(*s).dir_name)?)))
        .filter(|(_, n)| n.0 == stem)
        .collect();
    let width = numbered.iter().map(|(_, n)| n.2.max(n.1.to_string().len())).max().unwrap_or(1) + 1;
    let mut plan = Plan::default();
    let mut log = Vec::new();
    for (id, (stem, num, _, bang)) in numbered {
        let f = ws.get(id);
        let new = format!("{stem}{num:0width$}{bang}");
        if new != f.dir_name {
            log.push(serde_json::json!([f.dir_name, new]));
            plan.renames.push((f.dir.clone(), f.dir.with_file_name(&new)));
        }
    }
    if let Some(file) = lineage_file {
        plan.lineage.push(serde_json::json!({ "op": "widen-ids", "date": today(), "renames": log }).to_string());
        plan.lineage_file = Some(file);
    }
    plan.focus = Some(ws.get(member).dir.clone());
    Ok(plan)
}

// -------------------------------------------------------------------- move

/// Moves a fragment before/after/into another (DEL-003); its URN and
/// subfragments are kept, only the directory is renamed.
pub fn plan_move(ws: &Workspace, id: FragmentId, anchor: FragmentId, placement: Placement) -> PlanResult<Plan> {
    if ws.walk(id).contains(&anchor) {
        return Err("a fragment cannot be moved into itself".into());
    }
    let f = ws.get(id);
    if f.parent.is_none() {
        return Err("the document root cannot be moved".into());
    }
    let (parent, mut slot) = target_slot(ws, anchor, placement)?;
    let mut siblings = ws.get(parent).children.clone();
    if let Some(i) = siblings.iter().position(|s| *s == id) {
        siblings.remove(i);
        if i < slot {
            slot -= 1;
        }
    } else if sibling_aliases(ws, &siblings).contains(&f.alias) {
        return Err(format!("alias '{}' already exists at the target", f.alias));
    }
    let mut plan = Plan::default();
    let rest = f.dir_name.split_once('_').filter(|_| prefix_of(&f.dir_name).is_some()).map(|x| x.1).unwrap_or(&f.dir_name);
    let by_name = !matches!(scheme(ws, &siblings), Scheme::Prefixed { .. });
    let name = if by_name {
        rest.to_string() // order is given by the name
    } else {
        let n = new_dir_name(ws, &siblings, slot, "\u{0}", &mut plan);
        n.replace('\u{0}', rest)
    };
    let target = ws.get(parent).dir.join(&name);
    // Within a level sorted by name a move changes nothing: say so.
    if by_name && target == f.dir && !siblings.is_empty() {
        return Err("the order of these fragments is given by their names".into());
    }
    if target != f.dir {
        plan.renames.push((f.dir.clone(), target.clone()));
    }
    plan.focus = Some(target);
    Ok(plan)
}

// ------------------------------------------------------------------ delete

/// Links from outside the subtree of `id` pointing into it.
pub fn delete_impact(ws: &Workspace, id: FragmentId) -> Vec<Impact> {
    let subtree: HashSet<FragmentId> = ws.walk(id).into_iter().collect();
    let mut out = Vec::new();
    for &t in &subtree {
        let Some(urn) = &ws.get(t).urn else { continue };
        for r in ws.incoming(urn) {
            if subtree.contains(&r.from) || r.kind == LinkKind::Implicit {
                continue;
            }
            let l = ws.link(*r);
            out.push(Impact {
                id: LinkId { path: ws.get(r.from).dir.join(&l.file), byte: l.start.byte },
                kind: r.kind,
                from: r.from,
                to: t,
                rel: l.uri.rel().map(str::to_string),
            });
        }
    }
    out.sort_by(|a, b| (&a.id.path, a.id.byte).cmp(&(&b.id.path, b.id.byte)));
    out
}

pub(crate) fn find_link(ws: &Workspace, id: &LinkId) -> Option<LinkRef> {
    let from = ws.fragment_of_file(&id.path)?;
    let name = id.path.file_name()?.to_string_lossy().into_owned();
    ws.outgoing(from).into_iter().find(|r| {
        let l = ws.link(*r);
        l.file == name && l.start.byte == id.byte
    })
}

/// Position of a byte offset in `text`.
pub(crate) fn pos_at(text: &str, byte: usize) -> Pos {
    let before = &text[..byte];
    let line = before.matches('\n').count() as u32;
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    Pos { line, col_utf16: before[line_start..].encode_utf16().count() as u32, byte }
}

pub(crate) fn edit(path: &Path, text: &str, start: usize, end: usize, new_text: String) -> TextEdit {
    TextEdit { path: path.to_path_buf(), start: pos_at(text, start), end: pos_at(text, end), new_text }
}

/// Edits removing a link but keeping its text (Markdown and lists).
fn remove_link_edits(path: &Path, text: &str, start: usize, end: usize, label: Option<&str>) -> Vec<TextEdit> {
    let mut out = Vec::new();
    let line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = text[end..].find('\n').map(|i| end + i + 1).unwrap_or(text.len());
    let line = &text[line_start..line_end];

    // Reference definition or relation: delete the whole line.
    if let Some(label) = label.filter(|_| line.trim_start().starts_with('[')) {
        out.push(edit(path, text, line_start, line_end, String::new()));
        // Usages: `[][L]` → "", `[text][L]` → "text", `[L][]` → "L".
        let esc = regex::escape(label);
        let re = regex::Regex::new(&format!(r"\[([^\]\n]*)\]\[{esc}\]|\[({esc})\]\[\]")).expect("valid regex");
        for m in re.captures_iter(text) {
            let whole = m.get(0).unwrap();
            if whole.start() >= line_start && whole.start() < line_end {
                continue;
            }
            let keep = m.get(1).or(m.get(2)).map(|g| g.as_str()).unwrap_or("");
            out.push(edit(path, text, whole.start(), whole.end(), keep.to_string()));
        }
        return out;
    }
    if path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("relations.")) {
        out.push(edit(path, text, line_start, line_end, String::new()));
        return out;
    }
    // Inline `[text](uri)`: keep the text.
    if text[..start].ends_with("](") && text[end..].starts_with(')') {
        let close = start - 2;
        let mut depth = 0;
        for (i, c) in text[..close].char_indices().rev() {
            match c {
                ']' => depth += 1,
                '[' if depth == 0 => {
                    let inner = text[i + 1..close].to_string();
                    out.push(edit(path, text, i, end + 1, inner));
                    return out;
                }
                '[' => depth -= 1,
                _ => {}
            }
        }
    }
    // Anything else (HTML href, bare URI): remove the URI itself.
    out.push(edit(path, text, start, end, String::new()));
    out
}

/// What resolving links changes.
#[derive(Debug, Default)]
pub(crate) struct LinkEdits {
    pub edits: Vec<TextEdit>,
    /// Reference fragments whose inclusion is removed.
    pub deletes: Vec<PathBuf>,
    /// URNs links were pointed to.
    pub successors: Vec<String>,
}

/// Edits for the choices made for links (DEL-001). `drop_rev`: a pinned
/// revision does not carry over to another target.
pub(crate) fn resolve_links(ws: &Workspace, resolutions: &[(LinkId, Resolution)], drop_rev: bool) -> PlanResult<LinkEdits> {
    let mut out = LinkEdits::default();
    // Group edits per file; skip overlaps (two links in one construct).
    let mut texts: std::collections::HashMap<PathBuf, String> = std::collections::HashMap::new();
    for (link_id, res) in resolutions {
        let Some(r) = find_link(ws, link_id) else { continue };
        let l = ws.link(r).clone();
        let path = link_id.path.clone();
        let text = match texts.get(&path) {
            Some(t) => t.clone(),
            None => {
                let t = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                texts.insert(path.clone(), t.clone());
                t
            }
        };
        match res {
            Resolution::Break => {}
            Resolution::Update { urn } => {
                out.successors.push(urn.clone());
                let mut new_raw = l.raw.replacen(&l.uri.urn, urn, 1);
                if drop_rev {
                    new_raw = crate::trace::set_param(&new_raw, "rev", None);
                }
                out.edits.push(edit(&path, &text, l.start.byte, l.end.byte, new_raw));
            }
            Resolution::Remove => {
                if r.kind == LinkKind::Reference {
                    // An inclusion without target is useless: delete the reference fragment.
                    out.deletes.push(ws.get(r.from).dir.clone());
                } else {
                    out.edits.extend(remove_link_edits(&path, &text, l.start.byte, l.end.byte, l.label.as_deref()));
                }
            }
        }
    }
    out.edits.sort_by(|a, b| (&a.path, a.start.byte).cmp(&(&b.path, b.start.byte)));
    out.edits.dedup_by(|b, a| a.path == b.path && b.start.byte < a.end.byte);
    Ok(out)
}

/// Plans deleting `id` with its subtree, resolving incoming links (DEL-001).
/// `lineage_file` receives a log entry (LIN-001) when given.
pub fn plan_delete(
    ws: &Workspace,
    id: FragmentId,
    resolutions: &[(LinkId, Resolution)],
    lineage_file: Option<PathBuf>,
) -> PlanResult<Plan> {
    let f = ws.get(id);
    if f.parent.is_none() {
        return Err("the document root cannot be deleted here".into());
    }
    let LinkEdits { edits, deletes, mut successors } = resolve_links(ws, resolutions, false)?;
    let mut plan = Plan { edits, deletes, ..Default::default() };
    plan.deletes.push(f.dir.clone());
    if let Some(file) = lineage_file {
        successors.sort();
        successors.dedup();
        let urns: Vec<String> = ws.walk(id).iter().filter_map(|x| ws.get(*x).urn.clone()).collect();
        plan.lineage.push(
            serde_json::json!({
                "op": "delete",
                "date": today(),
                "urns": urns,
                "alias": ws.alias_path(id),
                "successors": successors,
            })
            .to_string(),
        );
        plan.lineage_file = Some(file);
    }
    plan.focus = f.parent.map(|p| ws.get(p).dir.clone());
    Ok(plan)
}

/// Renames with `git mv` so that Git tracks the move (STR-011). Returns false
/// if Git is not available or the source is not under version control.
pub fn git_mv(from: &Path, to: &Path) -> bool {
    let Some(cwd) = from.parent() else { return false };
    crate::proc::local("git")
        .arg("mv")
        .arg(from)
        .arg(to)
        .current_dir(cwd)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Executes a plan on the file system (for the CLI, tests and hosts without
/// their own file API). Text is written as UTF-8 with LF. Atomic: the plan is
/// checked first and rolled back completely on errors (NFR-002, see
/// [`crate::transact`]).
pub fn apply(plan: &Plan) -> std::io::Result<()> {
    crate::transact::apply(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_from_titles() {
        assert_eq!(alias_from_title("Purpose and Scope"), "PurposeAndScope");
        assert_eq!(alias_from_title("Übersicht der Größen"), "UebersichtDerGroessen");
        assert_eq!(alias_from_title("Eine sehr lange Überschrift mit vielen Wörtern"), "EineSehrLange");
        assert_eq!(alias_from_title("  !!! "), "Neu");
    }

    #[test]
    fn date_format() {
        let d = today();
        assert_eq!(d.len(), 10);
        assert!(d.starts_with("20"), "{d}");
    }

    #[test]
    fn numbered_aliases() {
        assert_eq!(numbered_alias("STR-010!"), Some(("STR-".into(), 10, 3, "!".into())));
        assert_eq!(numbered_alias("Intro"), None);
        assert_eq!(prefix_of("20_Intro"), Some((20, 2)));
        assert_eq!(prefix_of("Req-1!"), None);
    }

    #[test]
    fn link_removal_keeps_text() {
        let p = Path::new("text.md");
        let text = "See [the manual][Man] and [][Man].\n\n[Man]: dd:urn:uuid:1\n";
        let start = text.find("dd:").unwrap();
        let edits = remove_link_edits(p, text, start, start + "dd:urn:uuid:1".len(), Some("Man"));
        let mut out = text.to_string();
        let mut e = edits.clone();
        e.sort_by_key(|x| std::cmp::Reverse(x.start.byte));
        for x in e {
            out.replace_range(x.start.byte..x.end.byte, &x.new_text);
        }
        assert_eq!(out, "See the manual and .\n\n");

        let inline = "Go [there](dd:urn:uuid:2) now.\n";
        let s = inline.find("dd:").unwrap();
        let edits = remove_link_edits(p, inline, s, s + "dd:urn:uuid:2".len(), None);
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].new_text, "there");
    }
}
