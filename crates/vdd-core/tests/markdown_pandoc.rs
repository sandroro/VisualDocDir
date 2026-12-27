//! The rules for Markdown match what Pandoc does with the options of DocDir,
//! so an update of DocDir shows deviations (CHK-006). Skipped without Pandoc.
//!
//! dd:urn:uuid:2e6fd049-1f9c-4d4a-9e5e-46ccfdb6ca9d?rel=verify

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use vdd_core::text_check::{problems, repair};
use vdd_core::Content;

fn html(options: &str, text: &str) -> String {
    let mut p = Command::new("pandoc").args(["-r", options, "-t", "html", "--wrap=none"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    p.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap().replace('\n', "")
}

#[test]
fn rules_match_pandoc() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../external/DocDir/pkgs/compile-workdir/lib/redo/docdir.bash");
    let script = std::fs::read_to_string(script).expect("git submodule update --init");
    let from = script.split_whitespace().find(|w| w.starts_with("markdown_strict")).unwrap();
    if Command::new("pandoc").arg("--version").output().is_err() {
        eprintln!("skipped: no pandoc");
        return;
    }
    // Text, code, and what only the repaired text becomes.
    for (text, code, meant) in [
        ("T:\n- a\n- b\n", "list-joined", "<ul><li>a</li><li>b</li></ul>"),
        ("T:\n1. a\n", "list-joined", "<li>a</li></ol>"),
        ("T\n| a |\n|---|\n| 1 |\n", "table-joined", "<table>"),
        ("1. a\n  - b\n2. c\n", "list-indent", "<li>a<ul><li>b</li></ul></li><li>c</li></ol>"),
        ("- a\n - b\n", "list-indent", "<li>a<ul><li>b</li></ul></li>"),
        ("a <name> b\n", "html-unknown", "a &lt;name&gt; b"),
        ("a \\<name> b\n", "html-unknown", "a &lt;name&gt; b"),
        ("a <Größe des x> b\n", "html-unknown", "a &lt;Größe des x&gt; b"),
    ] {
        assert_eq!(problems(&Content::Markdown, text, false)[0].code, code, "{text}");
        assert!(!html(from, text).contains(meant), "no problem any more: {text}");
        let fixed = repair(&Content::Markdown, text).unwrap();
        assert!(html(from, &fixed).contains(meant), "{fixed}: {}", html(from, &fixed));
    }
    assert!(html(from, "- Eins.\nB\n").contains("<li>Eins. B</li>"), "list-continues");
    assert!(!html(from, "3. a\n").contains("start"), "list-number");
    // Links as `inspect::plan_link_ids` writes them (CHK-007).
    assert!(html(from, "x [A-1][A-1], y\n\n[A-1]: dd:urn:x\n").contains(">A-1</a>, y"));
    // Read as meant and therefore not reported.
    for (text, meant) in [("# H\n- a\n", "<ul>"), ("- a\n  - b\n", "<li>a<ul>"), ("- T:\n  - a\n", "<li>T:<ul>"), ("a <x, y> <2 u>\n", "&lt;x, y&gt; &lt;2 u&gt;")] {
        assert!(problems(&Content::Markdown, text, false).is_empty(), "{text}");
        assert!(html(from, text).contains(meant), "{text}");
    }
}
