//! Markdown that looks right in the source but that DocDir reads differently
//! or refuses (CHK-006): lists and tables without a blank line before them,
//! indentation that makes no sublist, `<name>` as a tag.
//!
//! Every rule was checked with the Pandoc and HTML Tidy of DocDir (options in
//! `docdir.bash`, `tidy.conf`). What DocDir reads as meant is no problem: a
//! list directly after a heading, sublists of two spaces below `-`.
//!
//! dd:urn:uuid:2e6fd049-1f9c-4d4a-9e5e-46ccfdb6ca9d?rel=implement

use crate::check::Severity;
use crate::md_table;
use crate::text_check::TextProblem;

/// Elements HTML Tidy knows; any other one makes the DocDir build fail.
const TAGS: &str = " a abbr acronym address applet area article aside audio b base basefont bdi bdo bgsound big blink blockquote body br button canvas caption center cite code col colgroup command data datalist dd del details dfn dialog dir div dl dt em embed fieldset figcaption figure font footer form frame frameset h1 h2 h3 h4 h5 h6 head header hgroup hr html i iframe ilayer img input ins isindex kbd keygen label layer legend li link listing main map mark marquee math menu menuitem meta meter multicol nav nobr noembed noframes nolayer noscript object ol optgroup option output p param picture plaintext pre progress q rb rbc rp rt rtc ruby s samp script section select server servlet slot small source spacer span strike strong style sub summary sup svg table tbody td template textarea tfoot th thead time title tr track tt u ul var video wbr xmp ";

/// Schemes of `<scheme:…>`, which is a link.
const SCHEMES: &str = " http https ftp file mailto urn data tel ";

fn tr(de: bool, en: &str, de_text: &str) -> String {
    if de { de_text } else { en }.to_string()
}

/// Start of a list item.
struct Item {
    lead: usize,
    /// Column of the text; what is indented this far belongs to the item.
    indent: usize,
    /// Number of an ordered item.
    number: Option<u32>,
}

fn list_item(l: &str) -> Option<Item> {
    let t = l.trim_start_matches(' ');
    let lead = l.len() - t.len();
    let digits = t.len() - t.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (marker, number) = match t.as_bytes().get(digits)? {
        b'-' | b'*' | b'+' if digits == 0 => (1, None),
        b'.' | b')' if digits > 0 => (digits + 1, Some(t[..digits].parse().ok()?)),
        _ => return None,
    };
    let rest = &t[marker..];
    let spaces = rest.len() - rest.trim_start_matches(' ').len();
    if spaces == 0 || rest.trim().is_empty() || is_rule(t) {
        return None;
    }
    // Five spaces and more are code within the item.
    Some(Item { lead, indent: lead + marker + if spaces > 4 { 1 } else { spaces }, number })
}

fn is_rule(t: &str) -> bool {
    let c: Vec<char> = t.chars().filter(|c| !c.is_whitespace()).collect();
    c.len() > 2 && matches!(c[0], '-' | '*' | '_') && c.iter().all(|x| *x == c[0])
}

fn is_refdef(l: &str) -> bool {
    let t = l.trim_start();
    l.len() - t.len() < 4 && t.starts_with('[') && !t.starts_with("[^") && t.find("]:").is_some_and(|i| i > 1 && !t[..i].contains(']'))
}

/// Block the current line is in.
enum Block {
    /// None is open: anything may start here.
    None,
    /// Text; `lines` so far.
    Text { lines: usize },
    List { lead: usize, indent: usize },
    /// Quote, table, HTML, code: ends with a blank line.
    Other,
}

/// Known problems of a Markdown text.
pub fn problems(text: &str, de: bool) -> Vec<TextProblem> {
    let (mut out, prose) = blocks(text, de);
    tags(text, &prose, de, &mut out);
    out
}

/// `text` with everything blanked out that is no running text: code,
/// headings, links with their texts, definitions, HTML tags. Bytes keep
/// their positions.
pub(crate) fn plain(text: &str) -> String {
    let (_, prose) = blocks(text, false);
    let Ok(s) = String::from_utf8(prose) else { return String::new() };
    let mut out = s.clone().into_bytes();
    let mut hide = |from: usize, to: usize| out[from..to].iter_mut().filter(|b| **b != b'\n').for_each(|b| *b = b' ');
    let mut at = 0;
    for l in s.split('\n') {
        if l.starts_with('#') || is_refdef(l) {
            hide(at, at + l.len());
        }
        at += l.len() + 1;
    }
    let mut i = 0;
    while let Some(n) = s[i..].find(['`', '<', '[']) {
        i += n;
        let r = &s[i..];
        let end = match r.as_bytes()[0] {
            b'`' => i + code_span(r),
            b'<' if r.starts_with("<!--") => i + r.find("-->").map_or(r.len(), |k| k + 3),
            b'<' => r.find(['>', '\n']).map_or(i + 1, |k| i + k + 1),
            _ => i + link(r),
        };
        if end > i + 1 {
            hide(i, end);
        }
        i = end;
    }
    String::from_utf8(out).unwrap_or_default()
}

/// Words of the text, without code and definitions.
pub(crate) fn words(text: &str) -> usize {
    let (_, prose) = blocks(text, false);
    let prose = String::from_utf8(prose).unwrap_or_default();
    prose.lines().filter(|l| !is_refdef(l)).flat_map(str::split_whitespace).filter(|w| w.contains(char::is_alphanumeric)).count()
}

/// Length of `[text]` with its `(target)` or `[label]`; 1 without an end.
fn link(r: &str) -> usize {
    let close = |r: &str, open: char, shut: char| {
        let mut depth = 0;
        for (i, c) in r.char_indices() {
            match c {
                c if c == open => depth += 1,
                c if c == shut => depth -= 1,
                '\n' if r[i + 1..].starts_with('\n') => return None,
                _ => {}
            }
            if depth == 0 {
                return Some(i + 1);
            }
        }
        None
    };
    let Some(text) = close(r, '[', ']') else { return 1 };
    let rest = &r[text..];
    text + match rest.chars().next() {
        Some('(') => close(rest, '(', ')').unwrap_or(0),
        Some('[') => close(rest, '[', ']').unwrap_or(0),
        _ => 0,
    }
}

/// Length of the code span `r` starts with, or of its backticks if none ends it.
fn code_span(r: &str) -> usize {
    let ticks = r.len() - r.trim_start_matches('`').len();
    let limit = r.find("\n\n").unwrap_or(r.len());
    let mut from = ticks;
    while let Some(k) = r[from..limit.max(from)].find('`').map(|k| k + from) {
        let run = r[k..].len() - r[k..].trim_start_matches('`').len();
        from = k + run;
        if run == ticks {
            return from;
        }
    }
    ticks
}

/// Problems of the blocks, and the text with its code lines blanked out.
fn blocks(text: &str, de: bool) -> (Vec<TextProblem>, Vec<u8>) {
    let mut out: Vec<TextProblem> = Vec::new();
    // The text without its code, for the search for tags.
    let mut prose = text.as_bytes().to_vec();
    let mut hide = |from: usize, to: usize| prose[from..to].iter_mut().filter(|b| **b != b'\n').for_each(|b| *b = b' ');
    let mut block = Block::None;
    let mut fence: Option<&str> = None;
    let mut blank = true;
    // Spaces the last wrongly indented item lacks, and its own indentation.
    let mut shift: Option<(usize, usize)> = None;
    let mut previous = "";
    let mut next = 0;
    for l in text.split('\n') {
        let start = next;
        next += l.len() + 1;
        let l = l.trim_end_matches('\r');
        let end = start + l.trim_end().len();
        let t = l.trim();
        let lead = l.len() - l.trim_start_matches(' ').len();
        let mark = &t[..t.len() - t.trim_start_matches(if t.starts_with('~') { '~' } else { '`' }).len()];
        if let Some(f) = fence {
            hide(start, start + l.len());
            if mark.starts_with(f) && mark.len() == t.len() {
                fence = None;
                blank = false;
            }
            continue;
        }
        if mark.len() >= 3 && !(mark.starts_with('`') && t[mark.len()..].contains('`')) {
            hide(start, start + l.len());
            fence = Some(mark);
            if !matches!(block, Block::List { indent, .. } if lead >= indent) {
                block = Block::None;
            }
            continue;
        }
        if t.is_empty() {
            blank = true;
            shift = None;
            if !matches!(block, Block::List { .. }) {
                block = Block::None;
            }
            continue;
        }
        let was_blank = std::mem::replace(&mut blank, false);
        let item = list_item(l);
        let line = |code, severity, message: String| TextProblem { code, severity, message, start: start + lead, end, fix: Vec::new() };

        if let Block::List { lead: base, indent } = block {
            if lead >= indent {
                if was_blank && lead >= indent + 4 {
                    hide(start, start + l.len());
                }
                previous = l;
                continue;
            }
            // Indented, but not far enough for a sublist.
            if lead > base {
                if let (Some(_), None) = (&item, &shift) {
                    let mut p = line(
                        "list-indent",
                        Severity::Warning,
                        if de {
                            format!("Unterpunkt nicht weit genug eingerückt: DocDir macht daraus keine Unterliste. Nötig sind {indent} Leerzeichen")
                        } else {
                            format!("sub-item not indented far enough: DocDir makes no sublist of it. It needs {indent} spaces")
                        },
                    );
                    p.fix.push((start, start, " ".repeat(indent - lead)));
                    out.push(p);
                    shift = Some((indent - lead, lead));
                    previous = l;
                    continue;
                }
                if let Some((n, _)) = shift.filter(|s| lead >= s.1) {
                    out.last_mut().expect("the problem of `shift`").fix.push((start, start, " ".repeat(n)));
                    previous = l;
                    continue;
                }
            }
            shift = None;
            if item.is_none() && !was_blank {
                // Wrapped lines are common; a new sentence at the margin hardly is one.
                let sentence = previous.trim_end().ends_with(['.', ':', '!', '?']) && t.starts_with(|c: char| c.is_uppercase());
                if lead <= base && (sentence || t.starts_with("# ") || t.starts_with("##")) {
                    out.push(line(
                        "list-continues",
                        Severity::Info,
                        tr(
                            de,
                            "text directly below a list: DocDir reads it as part of the last item. If it is not meant so, insert a blank line before it",
                            "Text direkt unter einer Liste: DocDir liest ihn als Teil des letzten Punktes. Ist das nicht gemeint, davor eine Leerzeile einfügen",
                        ),
                    ));
                }
                previous = l;
                continue;
            }
            if item.is_none() {
                block = Block::None;
            }
        }

        if let Block::Text { lines } = &mut block {
            *lines += 1;
            let lines = *lines;
            // Any other number is rather the end of a wrapped sentence.
            if let Some(i) = item.as_ref().filter(|i| i.lead < 4 && i.number.is_none_or(|n| n == 1)) {
                let mut p = line(
                    "list-joined",
                    Severity::Warning,
                    tr(
                        de,
                        "list directly below text: DocDir reads it as part of the paragraph, not as a list. It needs a blank line before it",
                        "Aufzählung direkt unter Text: DocDir liest sie als Teil des Absatzes, nicht als Liste. Davor fehlt eine Leerzeile",
                    ),
                );
                p.fix.push((start, start, "\n".into()));
                out.push(p);
                block = Block::List { lead: i.lead, indent: i.indent };
            } else if lines > 2 && t.contains('|') && previous.contains('|') && md_table::is_delimiter(t) {
                let head = start - text[..start - 1].rsplit('\n').next().map_or(0, str::len) - 1;
                let mut p = line(
                    "table-joined",
                    Severity::Warning,
                    tr(
                        de,
                        "table directly below text: DocDir reads it as part of the paragraph, not as a table. It needs a blank line before it",
                        "Tabelle direkt unter Text: DocDir liest sie als Teil des Absatzes, nicht als Tabelle. Davor fehlt eine Leerzeile",
                    ),
                );
                p.start = head;
                p.end = head + previous.trim_end().len();
                p.fix.push((head, head, "\n".into()));
                out.push(p);
                block = Block::Other;
            } else if t.starts_with('#') || t.starts_with('>') {
                block = if t.starts_with('>') { Block::Other } else { Block::None };
            }
            previous = l;
            continue;
        }
        if matches!(block, Block::Other) {
            if lead >= 4 && previous.starts_with("    ") {
                hide(start, start + l.len());
            }
            previous = l;
            continue;
        }

        // A new block, or the next item of a list.
        if lead >= 4 || l.starts_with('\t') {
            hide(start, start + l.len());
            block = Block::Other;
        } else if let Some(i) = item {
            if matches!(block, Block::None) && i.number.is_some_and(|n| n != 1) {
                let n = i.number.unwrap_or_default();
                out.push(line(
                    "list-number",
                    Severity::Info,
                    if de { format!("die Liste beginnt mit {n}, in DocDir aber immer mit 1") } else { format!("the list starts with {n}, but in DocDir always with 1") },
                ));
            }
            block = Block::List { lead: i.lead, indent: i.indent };
        } else if t.starts_with('#') || is_rule(t) || is_refdef(l) {
            block = Block::None;
        } else if t.starts_with(['>', '<', '|', ':', '~']) {
            block = Block::Other;
        } else {
            block = Block::Text { lines: 1 };
        }
        previous = l;
    }
    (out, prose)
}

/// End of the tag that starts at `i` (`<`) and its name, as Pandoc reads it.
fn tag(s: &str, i: usize) -> Option<(usize, &str)> {
    let rest = &s[i + 1..];
    let body = rest.strip_prefix('/').unwrap_or(rest);
    let name_len = body.find(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | ':'))).unwrap_or(body.len());
    let name = &body[..name_len];
    if !name.starts_with(char::is_alphabetic) {
        return None;
    }
    if name.split_once(':').is_some_and(|(scheme, _)| SCHEMES.contains(&format!(" {} ", scheme.to_lowercase()))) {
        return None;
    }
    let mut at = i + 1 + (rest.len() - body.len()) + name_len;
    // Attributes: names, with a value or without.
    loop {
        let r = &s[at..];
        let gap = r.len() - r.trim_start_matches(|c: char| c.is_whitespace() || c == '/').len();
        if r[..gap].contains("\n\n") || r[..gap].contains("//") {
            return None;
        }
        at += gap;
        let r = &s[at..];
        if r.starts_with('>') {
            return Some((at + 1, name));
        }
        let n = r.find(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))).unwrap_or(r.len());
        if gap == 0 || !r.starts_with(|c: char| c.is_alphabetic() || c == '_') {
            return None;
        }
        at += n;
        if let Some(v) = s[at..].strip_prefix('=') {
            let len = match v.chars().next()? {
                q @ ('"' | '\'') => v[1..].find(q)? + 2,
                _ => v.find(|c: char| c.is_whitespace() || c == '>')?,
            };
            at += 1 + len;
        }
    }
}

/// `<name>` in the text: Pandoc takes it for HTML, HTML Tidy refuses it.
fn tags(text: &str, prose: &[u8], de: bool, out: &mut Vec<TextProblem>) {
    // Only whole lines were hidden, so the text is still valid.
    let Ok(s) = std::str::from_utf8(prose) else { return };
    let mut i = 0;
    while let Some(n) = s[i..].find(['`', '<']) {
        i += n;
        let r = &s[i..];
        if r.starts_with('`') {
            i += code_span(r);
            continue;
        }
        if r.starts_with("<!--") {
            i += r.find("-->").map_or(r.len(), |k| k + 3);
            continue;
        }
        let Some((end, name)) = tag(s, i).filter(|_| !s[..i].ends_with("](")) else {
            i += 1;
            continue;
        };
        let lower = name.to_lowercase();
        if TAGS.contains(&format!(" {lower} ")) {
            // Drawings and formulas have elements of their own.
            let close = if matches!(lower.as_str(), "svg" | "math") && !r.starts_with("</") { r.find(&format!("</{name}")) } else { None };
            i = close.map_or(end, |k| i + k + 1);
            continue;
        }
        let closing = r.starts_with("</");
        let shown = &text[i..end];
        // A backslash does not help: DocDir's Markdown does not know `\<`.
        let from = if s[..i].ends_with('\\') { i - 1 } else { i };
        out.push(TextProblem {
            code: "html-unknown",
            severity: if closing { Severity::Warning } else { Severity::Error },
            message: match (de, closing) {
                (true, false) => format!("{shown} gilt als HTML-Element, das es nicht gibt: Der DocDir-Build bricht ab. Für Text &lt; schreiben oder Code daraus machen"),
                (true, true) => format!("{shown} gilt als HTML-Element, das es nicht gibt: DocDir lässt es weg. Für Text &lt; schreiben oder Code daraus machen"),
                (false, false) => format!("{shown} counts as an HTML element, which does not exist: the DocDir build fails. For text write &lt; or make it code"),
                (false, true) => format!("{shown} counts as an HTML element, which does not exist: DocDir drops it. For text write &lt; or make it code"),
            },
            start: from,
            end,
            fix: vec![(from, i + 1, "&lt;".into())],
        });
        i = end;
    }
}

#[cfg(test)]
mod tests {
    use super::problems;
    use crate::model::Content;
    use crate::text_check::repair;

    /// Outcome of each case checked with DocDir's Pandoc and HTML Tidy.
    #[test]
    fn traps_are_found_and_repaired() {
        for (text, code, repaired) in [
            ("Regeln:\n- a\n- b\n", "list-joined", Some("Regeln:\n\n- a\n- b\n")),
            ("Regeln:\r\n* a\r\n", "list-joined", Some("Regeln:\r\n\n* a\r\n")),
            ("Text\n1. a\n2. b\n", "list-joined", Some("Text\n\n1. a\n2. b\n")),
            ("# H\nText\n- a\n", "list-joined", Some("# H\nText\n\n- a\n")),
            ("Text\n| a | b |\n|---|---|\n| 1 | 2 |\n", "table-joined", Some("Text\n\n| a | b |\n|---|---|\n| 1 | 2 |\n")),
            ("1. a\n  - b\n  - c\n2. d\n", "list-indent", Some("1. a\n   - b\n   - c\n2. d\n")),
            ("1. a\n  - b\n    - c\n", "list-indent", Some("1. a\n   - b\n    - c\n")),
            ("- a\n - b\n- c\n", "list-indent", Some("- a\n  - b\n- c\n")),
            ("1. a\n\n  - b\n", "list-indent", Some("1. a\n\n   - b\n")),
            ("- a\n- b.\nDanach\n", "list-continues", None),
            ("3. a\n4. b\n", "list-number", None),
            ("Siehe <name> hier\n", "html-unknown", Some("Siehe &lt;name> hier\n")),
            ("x \\<name> y\n", "html-unknown", Some("x &lt;name> y\n")),
            ("- **<Größe>**: x\n", "html-unknown", Some("- **&lt;Größe>**: x\n")),
            ("# List<String>\n", "html-unknown", Some("# List&lt;String>\n")),
            ("a <Name des\nSystems> b\n", "html-unknown", Some("a &lt;Name des\nSystems> b\n")),
            ("| a |\n|---|\n| <n/> |\n", "html-unknown", Some("| a |\n|---|\n| &lt;n/> |\n")),
            ("a <dd:urn:uuid:1-2> b\n", "html-unknown", Some("a &lt;dd:urn:uuid:1-2> b\n")),
            ("a </name> b\n", "html-unknown", Some("a &lt;/name> b\n")),
            ("- a\n\n    <n>\n", "html-unknown", Some("- a\n\n    &lt;n>\n")),
        ] {
            let found = problems(text, true);
            assert_eq!(found.iter().map(|p| p.code).collect::<Vec<_>>(), [code], "{text}");
            let fixed = repair(&Content::Markdown, text);
            assert_eq!(fixed.as_deref(), repaired, "{text}");
            if let Some(f) = fixed {
                assert!(problems(&f, false).is_empty(), "{f}");
            }
        }
    }

    #[test]
    fn what_docdir_reads_as_meant_is_no_problem() {
        for ok in [
            "# H\n- a\n- b\n",
            "# H\nText\n",
            "- **T**: a\n  - b\n    - c\n- d\n",
            "- a\n    - b\n    - c\n",
            "- Text:\n  - a\n",
            "1. a\n   - b\n2. c\n",
            "- a\n\n- b\n\nText\n\n1. c\n",
            "- ein langer\nPunkt mit Umbruch\n",
            "[x]: dd:y\n- a\n",
            "Gebaut wurde es im Jahr\n2024. Danach nichts\n",
            "Text - a\n\n---\n\n* * *\n",
            "Text\n-5 Grad\n**fett**\n",
            "```\nText\n- a\n<name>\n```\n",
            "Text\n\n    <name>\n    <b2>\n",
            "- a\n\n      <n>\n",
            "`<name>` und ``a`<n>`` und `a\n<n>`\n",
            "a <br> <sub>2</sub> <a@b.de> <https://x.y/z> <urn:uuid:1> <!-- <n> -->\n",
            "a < b, <2 und 3>, <x, y>, <n b, <foo.bar>, Map<String,Int>, &lt;n>\n",
            "[a](<n>) <svg><g/></svg>\n",
            "| a |\n|---|\n| 1 |\n",
            "# H\n| a | b |\n|---|---|\n",
            "Begriff\n: Text\n",
            "> Text\n",
            "",
        ] {
            assert!(problems(ok, true).is_empty(), "{ok}: {:?}", problems(ok, true));
        }
    }
}
