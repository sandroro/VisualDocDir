//! Problems in Markdown: diagnostics, quick fixes and overview (CHK-006).
//!
//! dd:urn:uuid:2e6fd049-1f9c-4d4a-9e5e-46ccfdb6ca9d?rel=verify

use std::fs;

use vdd_lsp::check_req::CheckParams;
use vdd_lsp::diff_req::Scope;
use vdd_lsp::State;

#[test]
fn markdown_problems_have_quick_fixes_and_an_overview() {
    let base = std::env::temp_dir().join(format!("vdd-check-req-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let mut n = 0;
    let mut add = |path: &str, text: &str, article: bool| {
        n += 1;
        let dir = base.join(path);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("name.txt"), format!("urn:uuid:00000000-0000-4000-8000-{n:012}\n")).unwrap();
        fs::write(dir.join("text.md"), text).unwrap();
        if article {
            fs::write(dir.join("type.txt"), "article").unwrap();
        }
    };
    add("DocA", "# A\n", true);
    add("DocA/10_One", "# Eins\n\nÄ:\n- a\n\nB:\n- <name>\n", false);
    add("DocB", "# B\n\nC:\n- c\n", true);
    let base = fs::canonicalize(&base).unwrap();
    let file = base.join("DocA/10_One/text.md");
    let mut state = State::new(vec![base.clone()], "de");

    let published = state.diagnostics();
    let diags = &published.iter().find(|p| p.uri.to_file_path().unwrap() == file).unwrap().diagnostics;
    let find = |code: &str, line: u32| diags.iter().find(|d| d.code == Some(lsp_types::NumberOrString::String(code.into())) && d.range.start.line == line).cloned().unwrap();

    // One place, or all of the same kind.
    let actions = state.code_actions(&file, &[find("list-joined", 6)]);
    assert_eq!(actions.iter().map(|a| a.title.as_str()).collect::<Vec<_>>(), ["Leerzeile davor einfügen", "Leerzeile davor einfügen – überall in dieser Datei"]);
    let text = |i: usize| serde_json::to_string(&actions[i].edit).unwrap();
    assert!(text(0).contains(r"Ä:\n- a\n\nB:\n\n- <name>"), "{}", text(0));
    assert!(text(1).contains(r"Ä:\n\n- a\n\nB:\n\n- <name>"), "{}", text(1));
    let tag = state.code_actions(&file, &[find("html-unknown", 6)]);
    assert_eq!(tag.len(), 1);
    assert!(serde_json::to_string(&tag[0].edit).unwrap().contains("- &lt;name>"));

    let codes = |scope| {
        let list = state.problems(&CheckParams { dir: base.join("DocA"), scope }).unwrap();
        list.iter().filter(|p| p.code == "list-joined" || p.code == "html-unknown").map(|p| (p.document.clone(), p.code, p.line)).collect::<Vec<_>>()
    };
    let own = [("A".to_string(), "html-unknown", Some(7)), ("A".to_string(), "list-joined", Some(4)), ("A".to_string(), "list-joined", Some(7))];
    assert_eq!(codes(Scope::Dir), own);
    assert_eq!(codes(Scope::All), [&own[..], &[("B".to_string(), "list-joined", Some(4))]].concat());
    let _ = fs::remove_dir_all(&base);
}
