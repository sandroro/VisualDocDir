//! The preview uses the stylesheet of DocDir's HTML export unchanged (PRV-001).
//!
//! dd:urn:uuid:59846037-7494-4d35-9682-80e1eea9e0f6?rel=verify

use std::fs;
use std::path::Path;

/// Fails when the submodule (NFR-009) brings another stylesheet than the copy.
#[test]
fn preview_stylesheet_is_the_one_of_docdir() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = repo.join("external/DocDir/pkgs/export-html/style.css");
    let Ok(docdir) = fs::read_to_string(&path) else {
        // Every CI job that runs the tests checks out the submodule.
        assert!(std::env::var_os("CI").is_none(), "{} is missing: check out the submodule or adapt the path", path.display());
        eprintln!("skipped: submodule external/DocDir not checked out");
        return;
    };
    let copy = fs::read_to_string(repo.join("editors/web/docdir/style.css")).unwrap();
    // A Windows checkout of the submodule may have CRLF.
    assert!(docdir.replace("\r\n", "\n") == copy.replace("\r\n", "\n"), "copy {} to editors/web/docdir/style.css", path.display());
}
