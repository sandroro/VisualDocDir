//! Atomic plan execution (NFR-002): failure at every step leaves the
//! WorkingDir exactly as before; stale plans are refused before writing.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use vdd_core::links::Pos;
use vdd_core::structure::{apply, CreateFile, Plan, TextEdit};
use vdd_core::transact::check_plan;

fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            if p.is_dir() {
                out.insert(format!("{rel}/"), Vec::new());
                walk(root, &p, out);
            } else {
                out.insert(rel, fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn fixture(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("vdd-transact-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for (p, t) in [
        ("Doc/name.txt", "urn:uuid:root\n"),
        ("Doc/10_A/name.txt", "urn:uuid:a\n"),
        ("Doc/10_A/text.md", "# Alpha\n\nText über Ä.\n"),
        ("Doc/20_B/name.txt", "urn:uuid:b\n"),
        ("Doc/20_B/text.md", "# Beta\n"),
        ("Doc/30_C/text.md", "# Gamma\n"),
        ("Doc/30_C/sub/x.txt", "x\n"),
        (".vdd/lineage.jsonl", "{\"op\":\"old\"}\n"),
    ] {
        let path = root.join(p);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, t).unwrap();
    }
    root
}

fn pos(byte: usize) -> Pos {
    Pos { line: 0, col_utf16: byte as u32, byte }
}

/// Edit, two renames (a chain), creates in a new directory, a delete and the lineage log.
fn plan(root: &Path) -> Plan {
    let d = root.join("Doc");
    Plan {
        edits: vec![TextEdit { path: d.join("10_A/text.md"), start: pos(2), end: pos(7), new_text: "Anfang".into() }],
        renames: vec![(d.join("20_B"), d.join("25_B")), (d.join("10_A"), d.join("20_A"))],
        creates: vec![
            CreateFile { path: d.join("40_D/name.txt"), text: Some("urn:uuid:d\r\n".into()), data: None },
            CreateFile { path: d.join("40_D/text.md"), text: Some("# Delta\n".into()), data: None },
        ],
        deletes: vec![d.join("30_C")],
        lineage: vec!["{\"op\":\"test\"}".into()],
        lineage_file: Some(root.join(".vdd/lineage.jsonl")),
        focus: None,
        prefix_choice: None,
    }
}

#[test]
fn failure_at_any_step_restores_everything() {
    let root = fixture("fail");
    let before = tree(&root);
    // 1 edit, 2 renames, 2 creates, 1 delete, lineage = 7 steps.
    for step in 1..=7 {
        std::env::set_var("VDD_FAIL_STEP", step.to_string());
        let err = apply(&plan(&root)).expect_err("injected failure");
        assert!(err.to_string().contains(&format!("step {step}")), "{err}");
        assert_eq!(tree(&root), before, "state after failure at step {step}");
    }
    std::env::remove_var("VDD_FAIL_STEP");

    // Without failure: everything applied, no temporary or moved-aside files left.
    apply(&plan(&root)).unwrap();
    let after = tree(&root);
    assert_eq!(after["Doc/20_A/text.md"], "# Anfang\n\nText über Ä.\n".as_bytes());
    assert!(after.contains_key("Doc/25_B/name.txt"));
    assert_eq!(after["Doc/40_D/name.txt"], b"urn:uuid:d\n", "LF");
    assert!(!after.keys().any(|k| k.starts_with("Doc/30_C")));
    assert_eq!(after[".vdd/lineage.jsonl"], b"{\"op\":\"old\"}\n{\"op\":\"test\"}\n");
    assert!(!after.keys().any(|k| k.contains(".vdd-tmp") || k.contains(".vdd-del")), "{:?}", after.keys().collect::<Vec<_>>());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn stale_plans_are_refused_before_writing() {
    let root = fixture("stale");
    let d = root.join("Doc");
    let p = plan(&root);
    assert!(check_plan(&p).is_ok());

    // The file got shorter since planning.
    fs::write(d.join("10_A/text.md"), "# A").unwrap();
    let before = tree(&root);
    let err = apply(&p).unwrap_err().to_string();
    assert!(err.contains("changed since"), "{err}");
    assert_eq!(tree(&root), before);

    // Rename target already taken.
    fs::write(d.join("10_A/text.md"), "# Alpha\n\nText über Ä.\n").unwrap();
    fs::create_dir_all(d.join("25_B")).unwrap();
    let err = check_plan(&p).unwrap_err();
    assert!(err.contains("already exists") && err.contains("25_B"), "{err}");
    fs::remove_dir_all(d.join("25_B")).unwrap();

    // Source gone; a chain through a moved directory is fine.
    let chain = Plan { renames: vec![(d.join("20_B"), d.join("21_B")), (d.join("21_B"), d.join("22_B"))], ..Default::default() };
    assert!(check_plan(&chain).is_ok());
    let gone = Plan { renames: vec![(d.join("20_B"), d.join("21_B")), (d.join("20_B"), d.join("22_B"))], ..Default::default() };
    assert!(check_plan(&gone).unwrap_err().contains("does not exist"));
    let _ = fs::remove_dir_all(&root);
}
