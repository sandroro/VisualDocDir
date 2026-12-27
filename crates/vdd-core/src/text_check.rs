//! Known traps of the content of a fragment: text that looks right in the
//! source but that DocDir reads differently or refuses. The one place for
//! `check`, quick fixes and the visual editor to take problems and repair
//! from; the rules are in [`crate::table_check`] (CHK-004) and
//! [`crate::markdown_check`] (CHK-006).

use serde::Serialize;

use crate::check::Severity;
use crate::model::Content;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextProblem {
    pub code: &'static str,
    pub severity: Severity,
    pub message: String,
    /// Bytes of the affected part.
    pub start: usize,
    pub end: usize,
    /// Replacements that solve it without changing what the author meant.
    #[serde(skip)]
    pub(crate) fix: Vec<(usize, usize, String)>,
}

/// Known problems in `text`, a content file of kind `content`, in its order.
pub fn problems(content: &Content, text: &str, de: bool) -> Vec<TextProblem> {
    let mut out = crate::table_check::problems(content, text, de);
    if matches!(content, Content::Markdown) {
        out.extend(crate::markdown_check::problems(text, de));
        out.sort_by_key(|p| p.start);
    }
    out
}

/// `text` with everything repaired that has one obvious solution.
pub fn repair(content: &Content, text: &str) -> Option<String> {
    repair_where(content, text, |_| true)
}

/// Repairs only the problems `wanted` accepts.
pub fn repair_where(content: &Content, text: &str, wanted: impl Fn(&TextProblem) -> bool) -> Option<String> {
    let mut fixes: Vec<_> = problems(content, text, false).into_iter().filter(|p| wanted(p)).flat_map(|p| p.fix).collect();
    if fixes.is_empty() {
        return None;
    }
    fixes.sort();
    let mut out = text.to_string();
    for (start, end, new) in fixes.into_iter().rev() {
        out.replace_range(start..end, &new);
    }
    Some(out)
}
