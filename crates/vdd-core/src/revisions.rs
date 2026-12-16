//! Record revisions computed by DocDir (requirement REF-008).
//!
//! DocDir identifies a record by the SHA-256 of its canonical XML, which
//! contains the XHTML produced by Pandoc and HTML Tidy. That cannot be
//! reproduced without the DocDir pipeline, so revisions are read from the
//! `full` stage of a DocDir build (`fragment.full.xml`, attribute `rev`).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

use regex::Regex;

use crate::uri::RecordType;

/// Revisions of the records of one fragment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordRevs {
    pub fragment: Option<String>,
    pub item: Option<String>,
    pub subfragments: Option<String>,
}

/// Revisions by URN, read from one or more `fragment.full.xml` files.
#[derive(Debug, Clone, Default)]
pub struct Revisions {
    revs: HashMap<String, RecordRevs>,
    /// Files the revisions were read from, with modification time.
    pub sources: Vec<(PathBuf, Option<SystemTime>)>,
}

impl Revisions {
    /// Parses the XML of DocDir's `full` stage.
    pub fn parse(&mut self, xml: &str) {
        static TAG: OnceLock<Regex> = OnceLock::new();
        let tag = TAG.get_or_init(|| {
            Regex::new(r#"<(/?)(?:[\w-]+:)?(fragment|item|subfragments|name)\b([^>]*?)(/?)>"#).unwrap()
        });
        static REV: OnceLock<Regex> = OnceLock::new();
        let rev_re = REV.get_or_init(|| Regex::new(r#"\brev="([0-9a-f]{64})""#).unwrap());

        // Stack of open records: (element, rev, urn once its <name> is read).
        let mut stack: Vec<(&str, Option<String>, Option<String>)> = Vec::new();
        let mut name_start: Option<usize> = None;
        for c in tag.captures_iter(xml) {
            let whole = c.get(0).unwrap();
            let closing = !c[1].is_empty();
            let el = c.get(2).unwrap().as_str();
            let self_closing = !c[4].is_empty();
            if el == "name" {
                if closing {
                    if let (Some(start), Some(top)) = (name_start.take(), stack.last_mut()) {
                        if top.2.is_none() {
                            top.2 = Some(xml[start..whole.start()].trim().to_string());
                        }
                    }
                } else if !self_closing {
                    name_start = Some(whole.end());
                }
                continue;
            }
            if closing {
                let Some((el, rev, urn)) = stack.pop() else { continue };
                // An item's name is that of its fragment.
                let urn = urn.or_else(|| stack.last().and_then(|p| p.2.clone()));
                if let (Some(rev), Some(urn)) = (rev, urn) {
                    let e = self.revs.entry(urn).or_default();
                    match el {
                        "fragment" => e.fragment = Some(rev),
                        "item" => e.item = Some(rev),
                        _ => e.subfragments = Some(rev),
                    }
                }
            } else if !self_closing {
                let rev = rev_re.captures(&c[3]).map(|r| r[1].to_string());
                stack.push((el, rev, None));
            }
        }
    }

    /// Reads the given `fragment.full.xml` files.
    pub fn load(files: &[PathBuf]) -> Revisions {
        let mut r = Revisions::default();
        for f in files {
            if let Ok(xml) = fs::read_to_string(f) {
                r.parse(&xml);
                r.sources.push((f.clone(), fs::metadata(f).and_then(|m| m.modified()).ok()));
            }
        }
        r
    }

    /// `fragment.full.xml` files below `dir` (e.g. a Nix `result` link or
    /// `.vdd/build/<doc>-full` of the build button, PRV-002).
    pub fn discover(dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![(dir.to_path_buf(), 0)];
        while let Some((d, depth)) = stack.pop() {
            let Ok(entries) = fs::read_dir(&d) else { continue };
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let path = e.path();
                if path.is_dir() {
                    if depth < 6 && (!name.starts_with('.') || name == ".vdd") && !["node_modules", "target", "external"].contains(&name.as_str()) {
                        stack.push((path, depth + 1));
                    }
                } else if name == "fragment.full.xml" {
                    out.push(path);
                }
            }
        }
        out.sort();
        out
    }

    pub fn is_empty(&self) -> bool {
        self.revs.is_empty()
    }

    /// Current revision of the record `record` of `urn`.
    pub fn get(&self, urn: &str, record: &RecordType) -> Option<&str> {
        let r = self.revs.get(urn)?;
        match record {
            RecordType::Fragment => r.fragment.as_deref(),
            RecordType::Item => r.item.as_deref(),
            RecordType::Subfragments => r.subfragments.as_deref(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const C: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
    const D: &str = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";

    #[test]
    fn parses_nested_records() {
        let xml = format!(
            r#"<fragment xmlns="http://docdir.esg-gmbh.de" rev="{A}"><name>urn:x</name><item rev="{B}"><text><p>n</p></text><name>urn:x</name></item><subfragments rev="{C}"><name>urn:x</name><fragment rev="{D}"><name>urn:y</name><item><name>urn:y</name></item></fragment></subfragments></fragment>"#
        );
        let mut r = Revisions::default();
        r.parse(&xml);
        assert_eq!(r.get("urn:x", &RecordType::Fragment), Some(A));
        assert_eq!(r.get("urn:x", &RecordType::Item), Some(B));
        assert_eq!(r.get("urn:x", &RecordType::Subfragments), Some(C));
        assert_eq!(r.get("urn:y", &RecordType::Fragment), Some(D));
        assert_eq!(r.get("urn:y", &RecordType::Item), None);
    }
}
