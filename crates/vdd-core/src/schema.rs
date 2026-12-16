//! Meta data schemas (requirements SCH-001 … SCH-004).
//!
//! DocDir validates `meta.yaml` against RelaxNG compact schemas
//! (`*.meta.item.rnc`). This module understands the subset used for meta
//! fields – `element prefix:name { text | string "a" | string "b" | xsd:string
//! { pattern = "…" } }` with `?`, `*`, `+` – which is enough to validate values
//! and to offer completion and forms. Unsupported constructs make a field
//! "complex" (accepted without value check).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;
use serde::Serialize;

/// A meta schema shipped with VisualDocDir.
#[derive(Debug, Clone, Copy)]
pub struct BuiltinSchema {
    /// Namespace prefix, e.g. `req`.
    pub prefix: &'static str,
    /// Path in the repository.
    pub file: &'static str,
    /// German and English title.
    pub title: (&'static str, &'static str),
    /// Copied unchanged from DocDir (else defined by VisualDocDir).
    pub from_docdir: bool,
    pub source: &'static str,
}

/// Schemas embedded at build time: DocDir's own plus VisualDocDir's.
pub const BUILTIN_SCHEMAS: &[BuiltinSchema] = &[
    BuiltinSchema {
        prefix: "req",
        file: "schemas/req.meta.item.rnc",
        title: ("Anforderungen", "Requirements"),
        from_docdir: false,
        source: include_str!("../../../schemas/req.meta.item.rnc"),
    },
    BuiltinSchema {
        prefix: "tc",
        file: "schemas/tc.meta.item.rnc",
        title: ("Testfälle", "Test cases"),
        from_docdir: false,
        source: include_str!("../../../schemas/tc.meta.item.rnc"),
    },
    BuiltinSchema {
        prefix: "glo",
        file: "schemas/docdir/glo.meta.item.rnc",
        title: ("Glossar und Abkürzungen", "Glossary and abbreviations"),
        from_docdir: true,
        source: include_str!("../../../schemas/docdir/glo.meta.item.rnc"),
    },
    BuiltinSchema {
        prefix: "bib",
        file: "schemas/docdir/bib.meta.item.rnc",
        title: ("Literaturangaben", "Bibliography"),
        from_docdir: true,
        source: include_str!("../../../schemas/docdir/bib.meta.item.rnc"),
    },
    BuiltinSchema {
        prefix: "kdm",
        file: "schemas/docdir/kdm.meta.item.rnc",
        title: ("Dokumentkopf (KDM)", "Document header (KDM)"),
        from_docdir: true,
        source: include_str!("../../../schemas/docdir/kdm.meta.item.rnc"),
    },
];

/// Source of a shipped schema by prefix.
pub fn builtin_schema(prefix: &str) -> Option<&'static str> {
    BUILTIN_SCHEMAS.iter().find(|s| s.prefix == prefix).map(|s| s.source)
}

/// Documentation comments (`## …`) of the fields in an RNC source.
pub fn field_docs(src: &str) -> BTreeMap<String, String> {
    static EL: OnceLock<Regex> = OnceLock::new();
    let el = EL.get_or_init(|| Regex::new(r"element\s+(\w+):([\w.-]+)\s*\{").unwrap());
    let mut out = BTreeMap::new();
    let mut doc: Vec<&str> = Vec::new();
    for line in src.lines() {
        let t = line.trim();
        if let Some(d) = t.strip_prefix("##") {
            doc.push(d.trim());
            continue;
        }
        if let Some(c) = el.captures(t) {
            if !doc.is_empty() {
                out.insert(format!("{}:{}", &c[1], &c[2]), doc.join(" "));
            }
        }
        doc.clear();
    }
    out
}

/// Definition of one meta field.
#[derive(Debug, Clone, Default, Serialize)]
pub struct FieldDef {
    /// Key as written in `meta.yaml`, e.g. `req:status` or `language`.
    pub key: String,
    /// Allowed values, if the field is an enumeration.
    pub values: Vec<String>,
    /// Regular expression the value must match completely.
    pub pattern: Option<String>,
    /// The field may occur several times (YAML list).
    pub multiple: bool,
    /// Structured content (nested elements); values are not checked.
    pub complex: bool,
    /// Schema file the field comes from.
    pub source: String,
    /// Description from a `##` comment in the schema.
    pub doc: Option<String>,
}

/// All known meta fields, keyed by their `meta.yaml` key.
#[derive(Debug, Clone, Default)]
pub struct MetaSchema {
    pub fields: BTreeMap<String, FieldDef>,
    /// Namespace prefixes covered by a schema (e.g. `req`, `glo`).
    pub prefixes: BTreeSet<String>,
    /// Namespace URI per prefix.
    pub namespaces: BTreeMap<String, String>,
}

/// Result of validating one meta field value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldProblem {
    /// Unprefixed key that is not a DocDir core field.
    UnknownCoreField,
    /// Prefix has a schema, but the field is not part of it.
    UnknownField,
    /// No schema known for the prefix.
    UnknownPrefix(String),
    /// Value not in the enumeration.
    InvalidValue { value: String, allowed: Vec<String> },
    /// Value does not match the pattern.
    PatternMismatch { value: String, pattern: String },
    /// A list was given for a single-valued field.
    NotMultiple,
}

impl MetaSchema {
    /// DocDir core fields (from `pkgs/core/lib/item.rnc`) and all embedded schemas.
    pub fn builtin() -> MetaSchema {
        let mut s = MetaSchema::default();
        for (key, values, multiple, complex) in [
            ("type", &[][..], false, false),
            ("author", &[], false, false),
            ("date", &[], false, false),
            ("publisher", &[], false, false),
            ("shortName", &[], false, false),
            ("shortText", &[], false, false),
            ("view", &[], true, false),
            ("language", &["en_US", "de_DE"][..], false, false),
            (
                "classification",
                &["public", "company-internal", "company-confidential", "strictly-company-confidential", "vs-nfd"][..],
                false,
                false,
            ),
            ("link", &[], true, true),
        ] {
            s.fields.insert(
                key.to_string(),
                FieldDef {
                    key: key.to_string(),
                    values: values.iter().map(|v| v.to_string()).collect(),
                    multiple,
                    complex,
                    source: "docdir:item.rnc".into(),
                    ..Default::default()
                },
            );
        }
        for b in BUILTIN_SCHEMAS {
            s.add_rnc(b.source, &format!("builtin:{}", b.prefix));
        }
        s
    }

    /// Builtin schemas plus all `*.meta.item.rnc` files found below `dirs`.
    pub fn with_project_schemas(dirs: &[PathBuf]) -> MetaSchema {
        let mut s = MetaSchema::builtin();
        for dir in dirs {
            for file in find_schema_files(dir) {
                if let Ok(src) = fs::read_to_string(&file) {
                    s.add_rnc(&src, &file.to_string_lossy());
                }
            }
        }
        s
    }

    /// Adds the meta fields defined in a RelaxNG compact schema.
    pub fn add_rnc(&mut self, src: &str, source: &str) {
        static NS: OnceLock<Regex> = OnceLock::new();
        static EL: OnceLock<Regex> = OnceLock::new();
        static STR: OnceLock<Regex> = OnceLock::new();
        static PAT: OnceLock<Regex> = OnceLock::new();
        let ns = NS.get_or_init(|| Regex::new(r#"(?m)^\s*namespace\s+(\w+)\s*=\s*"([^"]*)""#).unwrap());
        let el = EL.get_or_init(|| Regex::new(r"element\s+(\w+):([\w.-]+)\s*\{").unwrap());
        let string = STR.get_or_init(|| Regex::new(r#"string\s+"([^"]*)""#).unwrap());
        let pat = PAT.get_or_init(|| Regex::new(r#"pattern\s*=\s*"([^"]*)""#).unwrap());

        let docs = field_docs(src);
        let src = strip_comments(src);
        for c in ns.captures_iter(&src) {
            self.prefixes.insert(c[1].to_string());
            self.namespaces.insert(c[1].to_string(), c[2].to_string());
        }
        for c in el.captures_iter(&src) {
            let open = c.get(0).unwrap().end();
            let Some(close) = matching_brace(&src, open) else { continue };
            let body = &src[open..close];
            // Nested field definitions are handled by their own match.
            let nested = el.is_match(body);
            let after = src[close + 1..].trim_start().chars().next();
            // `name = element p:x {…}` used elsewhere as `name*` / `name+`.
            let defined_as = src[..c.get(0).unwrap().start()]
                .trim_end()
                .strip_suffix('=')
                .and_then(|before| before.trim_end().rsplit(|ch: char| ch.is_whitespace()).next())
                .filter(|n| !n.is_empty());
            let repeated_by_name = defined_as.is_some_and(|n| {
                Regex::new(&format!(r"(^|[^\w.]){}\s*[*+]", regex::escape(n)))
                    .map(|re| re.is_match(&src))
                    .unwrap_or(false)
            });
            let key = format!("{}:{}", &c[1], &c[2]);
            let def = self.fields.entry(key.clone()).or_insert_with(|| FieldDef {
                key,
                source: source.to_string(),
                ..Default::default()
            });
            if def.doc.is_none() {
                def.doc = docs.get(&def.key).cloned();
            }
            def.multiple |= matches!(after, Some('*') | Some('+')) || repeated_by_name;
            def.complex |= nested;
            for v in string.captures_iter(body) {
                if !def.values.contains(&v[1].to_string()) {
                    def.values.push(v[1].to_string());
                }
            }
            if let Some(p) = pat.captures(body) {
                def.pattern = Some(p[1].to_string());
            }
        }
    }

    /// Validates one field. `value` is the YAML value of the field; `raw` is
    /// the scalar as written in the file, if known (YAML would read `01.00` as
    /// the number 1, while DocDir keeps the text).
    pub fn validate(&self, key: &str, value: &serde_yaml::Value, raw: Option<&str>) -> Vec<FieldProblem> {
        if key.starts_with('@') {
            return Vec::new(); // XML attributes such as "@xmlns:origin"
        }
        let Some(def) = self.fields.get(key) else {
            return vec![match key.split_once(':') {
                None => FieldProblem::UnknownCoreField,
                Some((p, _)) if self.prefixes.contains(p) => FieldProblem::UnknownField,
                Some((p, _)) => FieldProblem::UnknownPrefix(p.to_string()),
            }];
        };
        if def.complex {
            return Vec::new();
        }
        let values: Vec<&serde_yaml::Value> = match value {
            serde_yaml::Value::Sequence(s) => {
                if !def.multiple {
                    return vec![FieldProblem::NotMultiple];
                }
                s.iter().collect()
            }
            v => vec![v],
        };
        let single = values.len() == 1;
        let mut out = Vec::new();
        for v in values {
            let text = match raw.filter(|_| single && !v.is_mapping()) {
                Some(r) => r.to_string(),
                None => match scalar(v) {
                    Some(t) => t,
                    None => continue,
                },
            };
            if !def.values.is_empty() && !def.values.contains(&text) {
                out.push(FieldProblem::InvalidValue { value: text.clone(), allowed: def.values.clone() });
            }
            if let Some(p) = &def.pattern {
                let ok = Regex::new(&format!("^(?:{p})$")).map(|re| re.is_match(&text)).unwrap_or(true);
                if !ok {
                    out.push(FieldProblem::PatternMismatch { value: text, pattern: p.clone() });
                }
            }
        }
        out
    }
}

fn scalar(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::String(s) => Some(s.clone()),
        serde_yaml::Value::Number(n) => Some(n.to_string()),
        serde_yaml::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Removes `#` comments (RelaxNG compact has no `#` inside our string literals
/// except in patterns, which never contain `#` in the schemas we read).
fn strip_comments(src: &str) -> String {
    src.lines()
        .map(|l| match l.find('#') {
            Some(i) if !l[..i].contains('"') || l[..i].matches('"').count() % 2 == 0 => &l[..i],
            _ => l,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Index of the `}` matching the `{` just before `open`.
fn matching_brace(src: &str, open: usize) -> Option<usize> {
    let mut depth = 1;
    let mut in_str = false;
    for (i, c) in src[open..].char_indices() {
        match c {
            '"' => in_str = !in_str,
            '{' if !in_str => depth += 1,
            '}' if !in_str => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i);
                }
            }
            _ => {}
        }
    }
    None
}

/// `*.meta.item.rnc` files below `dir` (skipping VCS and build directories).
pub fn find_schema_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if !name.starts_with('.') && !["node_modules", "target", "result"].contains(&name.as_str()) {
                    stack.push(e.path());
                }
            } else if name.ends_with(".meta.item.rnc") {
                out.push(e.path());
            }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn y(s: &str) -> serde_yaml::Value {
        serde_yaml::from_str(s).unwrap()
    }

    #[test]
    fn builtin_knows_docdir_and_vdd_fields() {
        let s = MetaSchema::builtin();
        assert_eq!(s.fields["req:priority"].values, vec!["must", "should", "could", "wont"]);
        assert_eq!(s.fields["kdm:issue"].pattern.as_deref(), Some("((xx\\.xx)|([0-9]{2}\\.[0-9]{2}))?"));
        assert!(s.fields["kdm:signature"].multiple && s.fields["kdm:signature"].complex);
        assert!(s.fields["bib:type"].values.contains(&"book".to_string()));
        assert!(s.fields.contains_key("glo:abbr"));
    }

    #[test]
    fn validates_values() {
        let s = MetaSchema::builtin();
        assert!(s.validate("req:status", &y("draft"), None).is_empty());
        assert!(matches!(s.validate("req:status", &y("done"), None)[0], FieldProblem::InvalidValue { .. }));
        assert!(matches!(s.validate("kdm:issue", &y("1.0"), None)[0], FieldProblem::PatternMismatch { .. }));
        assert!(s.validate("kdm:issue", &y("01.00"), Some("01.00")).is_empty());
        assert_eq!(s.validate("req:status", &y("[draft]"), None), vec![FieldProblem::NotMultiple]);
        assert!(s.validate("view", &y("[a, b]"), None).is_empty());
        assert_eq!(s.validate("foo", &y("x"), None), vec![FieldProblem::UnknownCoreField]);
        assert_eq!(s.validate("req:foo", &y("x"), None), vec![FieldProblem::UnknownField]);
        assert_eq!(s.validate("wd:custom1", &y("x"), None), vec![FieldProblem::UnknownPrefix("wd".into())]);
        assert!(s.validate("@xmlns:origin", &y("x"), None).is_empty());
    }

    #[test]
    fn project_schema_adds_prefix() {
        let mut s = MetaSchema::builtin();
        s.add_rnc(
            "namespace wd = \"http://docdir.esg-gmbh.de/workingdir\"\nworkingdir =\n  element wd:custom1 {text}?\n& element wd:condition { string \"cond1\" }\n",
            "test",
        );
        assert!(s.validate("wd:custom1", &y("anything"), None).is_empty());
        assert!(!s.validate("wd:condition", &y("x"), None).is_empty());
    }
}
