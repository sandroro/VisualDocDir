//! DocDir link URIs.
//!
//! Mirrors `pkgs/luaPkgs/dd-uri-c14n` of DocDir: the short forms `dd:` and
//! `dd/` are expanded to `docdir:///`, and a missing record type defaults to
//! `fragment`.

use std::fmt;

/// The record a DocDir link points to.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RecordType {
    Fragment,
    Subfragments,
    Item,
    Annotation,
    /// A record type DocDir does not know; kept verbatim.
    Other(String),
}

impl RecordType {
    fn parse(s: &str) -> RecordType {
        match s {
            "fragment" => RecordType::Fragment,
            "subfragments" => RecordType::Subfragments,
            "item" => RecordType::Item,
            "annotation" => RecordType::Annotation,
            other => RecordType::Other(other.to_string()),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            RecordType::Fragment => "fragment",
            RecordType::Subfragments => "subfragments",
            RecordType::Item => "item",
            RecordType::Annotation => "annotation",
            RecordType::Other(s) => s,
        }
    }
}

/// A parsed DocDir URI such as `dd:urn:uuid:…/subfragments?rel=see`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DdUri {
    /// The DocDir name (URN) of the target, e.g. `urn:uuid:…`.
    pub urn: String,
    pub record: RecordType,
    /// Whether the record type was written explicitly.
    pub record_explicit: bool,
    /// Query parameters in their original order.
    pub query: Vec<(String, String)>,
}

impl DdUri {
    /// Parses any of the accepted spellings:
    /// `docdir:///<urn>[/<record>][?query]`, `dd:<urn>…` and `dd/<urn>…`.
    pub fn parse(s: &str) -> Option<DdUri> {
        let s = s.trim();
        let rest = s
            .strip_prefix("docdir:///")
            .or_else(|| s.strip_prefix("dd:"))
            .or_else(|| s.strip_prefix("dd/"))?;
        if !rest.starts_with("urn:") {
            return None;
        }
        let (path, query) = match rest.split_once('?') {
            Some((p, q)) => (p, Some(q)),
            None => (rest, None),
        };
        let (urn, record) = match path.split_once('/') {
            Some((u, r)) if !r.is_empty() => (u, Some(r)),
            Some((u, _)) => (u, None),
            None => (path, None),
        };
        if urn.len() <= "urn:".len() {
            return None;
        }
        let query = query
            .map(|q| {
                q.split('&')
                    .filter(|kv| !kv.is_empty())
                    .map(|kv| match kv.split_once('=') {
                        Some((k, v)) => (k.to_string(), v.to_string()),
                        None => (kv.to_string(), String::new()),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(DdUri {
            urn: urn.to_string(),
            record: record.map(RecordType::parse).unwrap_or(RecordType::Fragment),
            record_explicit: record.is_some(),
            query,
        })
    }

    pub fn param(&self, key: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Relation type (`rel=`), if any.
    pub fn rel(&self) -> Option<&str> {
        self.param("rel")
    }

    /// Pinned revision (`rev=`), if any.
    pub fn rev(&self) -> Option<&str> {
        self.param("rev")
    }

    /// View selector (`view=`), if any.
    pub fn view(&self) -> Option<&str> {
        self.param("view")
    }

    /// Canonical form as produced by DocDir: `docdir:///<urn>/<record>[?query]`.
    pub fn canonical(&self) -> String {
        let mut s = format!("docdir:///{}/{}", self.urn, self.record.as_str());
        self.push_query(&mut s);
        s
    }

    /// Short form as authors usually write it: `dd:<urn>[/<record>][?query]`.
    /// The record type is only written when it was explicit or is not `fragment`.
    pub fn short(&self) -> String {
        let mut s = format!("dd:{}", self.urn);
        if self.record_explicit || self.record != RecordType::Fragment {
            s.push('/');
            s.push_str(self.record.as_str());
        }
        self.push_query(&mut s);
        s
    }

    fn push_query(&self, s: &mut String) {
        for (i, (k, v)) in self.query.iter().enumerate() {
            s.push(if i == 0 { '?' } else { '&' });
            s.push_str(k);
            if !v.is_empty() {
                s.push('=');
                s.push_str(v);
            }
        }
    }
}

impl fmt::Display for DdUri {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.short())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_short_form() {
        let u = DdUri::parse("dd:urn:uuid:511cd3b1-52a0-42bc-8b1a-2954a5ecfd37?rel=apply").unwrap();
        assert_eq!(u.urn, "urn:uuid:511cd3b1-52a0-42bc-8b1a-2954a5ecfd37");
        assert_eq!(u.record, RecordType::Fragment);
        assert!(!u.record_explicit);
        assert_eq!(u.rel(), Some("apply"));
        assert_eq!(
            u.canonical(),
            "docdir:///urn:uuid:511cd3b1-52a0-42bc-8b1a-2954a5ecfd37/fragment?rel=apply"
        );
    }

    #[test]
    fn parses_record_type_and_query() {
        let u = DdUri::parse("docdir:///urn:dummy/subfragments?view=v1&rev=abc").unwrap();
        assert_eq!(u.urn, "urn:dummy");
        assert_eq!(u.record, RecordType::Subfragments);
        assert_eq!(u.view(), Some("v1"));
        assert_eq!(u.rev(), Some("abc"));
        assert_eq!(u.short(), "dd:urn:dummy/subfragments?view=v1&rev=abc");
    }

    #[test]
    fn parses_slash_short_form_and_foreign_urns() {
        let u = DdUri::parse("dd/urn:telelogic::1-4cef7804447b455f-M-00018bc3").unwrap();
        assert_eq!(u.urn, "urn:telelogic::1-4cef7804447b455f-M-00018bc3");
    }

    #[test]
    fn rejects_non_docdir() {
        assert!(DdUri::parse("https://example.org").is_none());
        assert!(DdUri::parse("dd:foo").is_none());
        assert!(DdUri::parse("dd:urn:").is_none());
    }
}
