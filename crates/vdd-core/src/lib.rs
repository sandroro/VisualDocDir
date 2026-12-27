//! Core of VisualDocDir: a lossless model of DocDir WorkingDirs, an index of
//! fragments and links, speaking names and DocDir-compatible checks.

pub mod alias_style;
pub mod b64;
pub mod check;
pub mod code_links;
pub mod config;
pub mod doc_diff;
pub mod doc_diff_report;
pub mod docdir;
pub mod document;
pub mod export_md;
pub mod implicit;
pub mod inspect;
pub mod import;
pub mod links;
pub mod markdown_check;
pub mod md_table;
pub mod model;
pub mod naming;
pub mod numbering;
pub mod ops;
pub mod proc;
pub mod proc_log;
pub mod objects;
pub mod promote;
pub mod revisions;
pub mod schema;
pub mod schema_doc;
pub mod structure;
pub mod swap;
pub mod table_check;
pub mod text_check;
pub mod trace;
pub mod trace_diff;
pub mod transact;
pub mod uri;
pub mod workspace;

/// DocDir commit VisualDocDir is built and tested against (ENV-004);
/// same as the submodule `external/DocDir` and the input of `flake.nix`.
pub const DOCDIR_COMMIT: &str = "1be9907f019c658c04a7a0f124d201faa7884ea4";

/// DocDir's Docker image of the same version, used for builds if it is on
/// this machine (ENV-002); as in `editors/vscode/src/imagelib.ts`.
pub const DOCDIR_IMAGE: &str = "ghcr.io/sandroro/docdir:v1.2.0";

pub use check::{check, CheckOptions, Diagnostic, Severity};
pub use revisions::Revisions;
pub use schema::MetaSchema;
pub use model::{Content, Fragment, FragmentId};
pub use uri::{DdUri, RecordType};
pub use workspace::{path_key, LinkKind, LinkRef, Workspace};

/// A new, random DocDir name (`urn:uuid:…`, UUID version 4), as DocDir's
/// manual recommends.
///
/// Randomness comes from `RandomState`, whose keys the standard library takes
/// from the operating system; time, process id and a counter are mixed in.
/// This avoids a native dependency (getrandom needs `dlltool` on windows-gnu).
pub fn new_urn() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let half = |salt: u64| {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(salt);
        h.write_u64(n);
        h.write_u128(nanos);
        h.write_u32(std::process::id());
        h.finish()
    };
    let mut b = [0u8; 16];
    b[..8].copy_from_slice(&half(1).to_le_bytes());
    b[8..].copy_from_slice(&half(2).to_le_bytes());
    b[6] = (b[6] & 0x0f) | 0x40; // version 4
    b[8] = (b[8] & 0x3f) | 0x80; // RFC 4122 variant
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("urn:uuid:{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

#[cfg(test)]
mod tests {
    #[test]
    fn new_urns_are_unique_v4() {
        let urns: std::collections::HashSet<String> = (0..10_000).map(|_| super::new_urn()).collect();
        assert_eq!(urns.len(), 10_000);
        let u = super::new_urn();
        assert_eq!(u.len(), "urn:uuid:".len() + 36);
        assert_eq!(&u[23..24], "4", "{u}");
        assert!("89ab".contains(&u[28..29]), "{u}");
    }
}
