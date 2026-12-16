//! Implicit links (REF-009), revisions (REF-008), external roots (REF-010)
//! and merge checks (COL-003).

use std::fs;
use std::path::{Path, PathBuf};

use lsp_types as lsp;
use vdd_core::LinkKind;
use vdd_lsp::State;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("vdd-p1-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

fn codes(state: &mut State) -> Vec<(String, String)> {
    state
        .diagnostics()
        .into_iter()
        .flat_map(|p| {
            let file = p.uri.path().to_string();
            p.diagnostics.into_iter().map(move |d| {
                let code = match d.code {
                    Some(lsp::NumberOrString::String(c)) => c,
                    _ => String::new(),
                };
                (file.clone(), code)
            })
        })
        .collect()
}

#[test]
fn implicit_links_follow_docdir_rules() {
    let wd = repo().join("external/DocDir/doc/examples/WorkingDir");
    if !wd.join("name.txt").is_file() {
        return; // submodule not checked out
    }
    let state = State::new(vec![wd.clone()], "de");
    let f = state.ws.fragments.iter().find(|f| f.dir_name == "6_ImplRef").unwrap();
    let lines: Vec<u32> = f.implicit_links.iter().map(|l| l.start.line).collect();
    // Line 3: plain, line 5: bold, line 7: "Test-Table 1" (word match);
    // line 9 is an explicit link and must not be linked implicitly.
    assert_eq!(lines, vec![2, 4, 6], "{:?}", f.implicit_links);

    // Hover on the implicit link names the target and marks it as implicit.
    let file = f.dir.join("text.md");
    let l = &f.implicit_links[0];
    let h = state.hover(&file, lsp::Position::new(l.start.line, l.start.col_utf16 + 1)).expect("hover");
    let lsp::HoverContents::Markup(m) = h.contents else { panic!() };
    assert!(m.value.contains("impliziter Link"), "{}", m.value);

    // Backlinks of the target include the implicit link.
    let target = state.ws.resolve(&l.uri).unwrap();
    let urn = state.ws.get(target).urn.clone().unwrap();
    assert!(state.ws.incoming(&urn).iter().any(|r| r.kind == LinkKind::Implicit));
}

#[test]
fn pinned_revisions_are_compared_with_the_last_build() {
    let root = temp("rev");
    let current = "1".repeat(64);
    let old = "0".repeat(64);
    fs::create_dir_all(root.join("doc/10_A")).unwrap();
    fs::create_dir_all(root.join("doc/20_B")).unwrap();
    fs::write(root.join("doc/name.txt"), "urn:uuid:doc\n").unwrap();
    fs::write(root.join("doc/type.txt"), "article\n").unwrap();
    fs::write(root.join("doc/text.md"), "# Doc\n").unwrap();
    fs::write(root.join("doc/10_A/name.txt"), "urn:uuid:a\n").unwrap();
    fs::write(root.join("doc/10_A/text.md"), "# A\n").unwrap();
    fs::write(root.join("doc/20_B/name.txt"), "urn:uuid:b\n").unwrap();
    fs::write(root.join("doc/20_B/text.md"), "# B\n").unwrap();
    fs::write(root.join("doc/20_B/relations.list"), format!("dd:urn:uuid:a?rel=refine&rev={old}\n")).unwrap();
    // Output of the DocDir `full` stage, e.g. a Nix result link.
    fs::create_dir_all(root.join("result")).unwrap();
    fs::write(
        root.join("result/fragment.full.xml"),
        format!(r#"<fragment rev="{}"><name>urn:uuid:a</name><item rev="{}"><name>urn:uuid:a</name></item></fragment>"#, current, "2".repeat(64)),
    )
    .unwrap();

    let mut state = State::new(vec![root.clone()], "de");
    let diags = state.diagnostics();
    let d = diags
        .iter()
        .flat_map(|p| p.diagnostics.iter())
        .find(|d| d.code == Some(lsp::NumberOrString::String("rev-outdated".into())))
        .expect("outdated revision reported")
        .clone();
    let rel = root.join("doc/20_B/relations.list");
    let actions = state.code_actions(&rel, &[d]);
    let edit = &actions[0].edit.as_ref().unwrap().changes.as_ref().unwrap().values().next().unwrap()[0];
    assert_eq!(edit.new_text, format!("dd:urn:uuid:a?rel=refine&rev={current}"));

    // After applying the fix the warning disappears.
    state.open_document(rel.clone(), format!("{}\n", edit.new_text));
    assert!(codes(&mut state).iter().all(|(_, c)| c != "rev-outdated"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn merge_leftovers_are_reported() {
    let root = temp("merge");
    fs::write(root.join("name.txt"), "urn:uuid:doc\n").unwrap();
    fs::write(root.join("type.txt"), "article\n").unwrap();
    fs::write(root.join("text.md"), "# Doc\n").unwrap();
    for (d, urn) in [("20_A", "a"), ("20_B", "b")] {
        fs::create_dir_all(root.join(d)).unwrap();
        fs::write(root.join(d).join("name.txt"), format!("urn:uuid:{urn}\n")).unwrap();
    }
    fs::write(root.join("20_A/text.md"), "# A\n").unwrap();
    fs::write(root.join("20_B/text.md"), "<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> branch\n").unwrap();
    let mut state = State::new(vec![root.clone()], "en");
    let c = codes(&mut state);
    assert_eq!(c.iter().filter(|(_, c)| c == "merge-conflict").count(), 3);
    assert_eq!(c.iter().filter(|(_, c)| c == "sort-prefix-duplicate").count(), 2);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn submodules_resolve_links_but_are_not_checked() {
    if !repo().join("external/DocDir/doc/DD/name.txt").is_file() {
        return;
    }
    let mut state = State::new(vec![repo()], "de");
    let c = codes(&mut state);
    // Links from doc/VDDReq to the DocDir manuals resolve via the submodule …
    assert!(c.iter().all(|(_, code)| !code.ends_with("-unresolved")), "{c:?}");
    // … and the submodule's own (deliberately broken) examples are not reported.
    assert!(c.iter().all(|(f, _)| !f.contains("external/DocDir")), "{c:?}");
}
