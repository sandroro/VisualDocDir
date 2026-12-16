//! TRC-006: VisualDocDir's own source code links its requirements in
//! comments; every well-formed link must resolve.

use std::path::Path;

use vdd_core::code_links::{reportable, scan, DEFAULT_EXTENSIONS};
use vdd_core::Workspace;

#[test]
fn own_code_links_resolve() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ws = Workspace::open(&repo.join("doc"));
    let ext: Vec<String> = DEFAULT_EXTENSIONS.iter().map(|s| s.to_string()).collect();
    let links: Vec<_> = scan(&repo.join("crates"), &ext).into_iter().chain(scan(&repo.join("editors"), &ext)).collect();
    let real: Vec<_> = links.iter().filter(|c| reportable(&c.link.uri.urn)).collect();
    assert!(real.len() >= 8, "{} links", real.len());
    let broken: Vec<String> = real
        .iter()
        .filter(|c| ws.resolve(&c.link.uri).is_none())
        .map(|c| format!("{}:{} {}", c.path.display(), c.link.start.line + 1, c.link.uri.urn))
        .collect();
    assert!(broken.is_empty(), "{broken:#?}");
}
