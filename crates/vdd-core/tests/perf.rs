//! Performance check for NFR-001 (run with `cargo test --release -- --ignored`).

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use vdd_core::{check, CheckOptions, Workspace};

fn write(p: PathBuf, s: &str) {
    fs::write(p, s).unwrap();
}

/// Builds an article with 100 sections of 99 requirements each (10 000 fragments).
fn big_tree() -> PathBuf {
    let root = std::env::temp_dir().join("vdd-perf-10k");
    if root.join("100_S100").exists() {
        return root;
    }
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    write(root.join("name.txt"), "urn:uuid:root\n");
    write(root.join("type.txt"), "article\n");
    write(root.join("text.md"), "# Big\n");
    for s in 1..=100 {
        let sd = root.join(format!("{s:03}_S{s}"));
        fs::create_dir(&sd).unwrap();
        write(sd.join("name.txt"), &format!("urn:uuid:s{s}\n"));
        write(sd.join("text.md"), &format!("# Section {s}\n"));
        for r in 1..=99 {
            let rd = sd.join(format!("R{s}-{r}!"));
            fs::create_dir(&rd).unwrap();
            write(rd.join("name.txt"), &format!("urn:uuid:r{s}-{r}\n"));
            write(rd.join("meta.yaml"), &format!("date: 2026-11-24\nshortText: Req {s}-{r}\n"));
            write(rd.join("text.md"), &format!("Text [][x].\n\n[x]: dd:urn:uuid:s{s}?rel=see\n"));
            write(rd.join("relations.list"), "dd:urn:uuid:r1-1?rel=refine\n");
        }
    }
    root
}

#[test]
#[ignore]
fn ten_thousand_fragments() {
    let root = big_tree();

    let t = Instant::now();
    let mut ws = Workspace::open(&root);
    let load = t.elapsed();
    assert_eq!(ws.fragments.len(), 10_001);

    let t = Instant::now();
    let diags = check(&ws, &CheckOptions::default());
    let full_check = t.elapsed();
    assert!(diags.is_empty(), "{:?}", &diags[..diags.len().min(3)]);

    // A keystroke: update one file, re-check.
    let file = root.join("050_S50").join("R50-50!").join("text.md");
    let t = Instant::now();
    assert!(ws.update_file(&file, Some("Edited [][x].\n\n[x]: dd:urn:uuid:s1?rel=see\n".into())));
    let _ = check(&ws, &CheckOptions::default());
    let keystroke = t.elapsed();

    eprintln!("load {load:?}, check {full_check:?}, keystroke (update + check) {keystroke:?}");
    assert!(load.as_millis() < 2000, "NFR-001: indexing must take < 2 s");
    assert!(keystroke.as_millis() < 50, "NFR-001: edits must be processed in < 50 ms");
}
