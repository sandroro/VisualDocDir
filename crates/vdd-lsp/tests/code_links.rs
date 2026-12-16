//! TRC-006: DocDir links in source code comments – hover, inlay name,
//! definition, completion, references, diagnostics, backlinks in the editor.

use std::fs;
use std::path::Path;

use lsp_types as lsp;
use vdd_lsp::State;

const REQ: &str = "urn:uuid:11111111-2222-4333-8444-555555555555";
const GONE: &str = "urn:uuid:99999999-2222-4333-8444-555555555555";

fn write(p: &Path, t: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, t).unwrap();
}

#[test]
fn links_in_code_comments() {
    let base = std::env::temp_dir().join(format!("vdd-lsp-code-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    write(&base.join("Spec/name.txt"), "urn:uuid:00000000-0000-4000-8000-000000000001");
    write(&base.join("Spec/type.txt"), "article");
    write(&base.join("Spec/text.md"), "# Spezifikation\n");
    write(&base.join("Spec/10_Exp/name.txt"), REQ);
    write(&base.join("Spec/10_Exp/text.md"), "Das System muss exportieren.\n");
    write(&base.join("Spec/10_Exp/meta.yaml"), "shortText: Export\n");
    let src = base.join("src/export.rs");
    let code = format!("// dd:{REQ}?rel=implement\nfn export() {{}}\nconst T: &str = \"dd:{REQ}\";\n// dd:{GONE}\n");
    write(&src, &code);
    // Build output is not searched.
    write(&base.join("target/debug/gen.rs"), &format!("// dd:{REQ}\n"));

    let mut state = State::new(vec![base.clone()], "de");
    let at = |line, ch| lsp::Position::new(line, ch);

    // Hover and definition on the link in the comment.
    let hover = state.hover(&src, at(0, 10)).expect("hover");
    let lsp::HoverContents::Markup(m) = hover.contents else { panic!() };
    assert!(m.value.contains("implement"), "{}", m.value);
    let def = state.definition(&src, at(0, 10)).expect("definition");
    assert!(def.uri.path().ends_with("10_Exp/text.md"), "{}", def.uri);
    // Not on the string literal.
    assert!(state.hover(&src, at(2, 20)).is_none());

    // Speaking name after the link; none for the broken one.
    let hints = state.inlay_hints(&src);
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].position.line, 0);

    // References of the fragment include the code location.
    let refs = state.references(&base.join("Spec/10_Exp/text.md"), at(0, 0));
    assert_eq!(refs.len(), 1);
    assert!(refs[0].uri.path().ends_with("src/export.rs"));

    // Broken link in a comment: warning in the source file.
    let diags = state.diagnostics();
    let d = diags.iter().find(|p| p.uri.path().ends_with("src/export.rs")).expect("diagnostics of the code file");
    assert_eq!(d.diagnostics.len(), 1);
    assert_eq!(d.diagnostics[0].range.start.line, 3);

    // Backlinks in the editor model.
    let model = state.document(&base.join("Spec")).unwrap();
    let f = model.fragments.iter().find(|f| f.urn.as_deref() == Some(REQ)).unwrap();
    assert_eq!(f.code_refs.len(), 1);
    assert_eq!(f.code_refs[0].rel.as_deref(), Some("implement"));
    assert_eq!(f.code_refs[0].line, 0);

    // Completion of `dd:` in a comment inserts URN and rel=implement.
    let edited = format!("{code}// see dd:");
    state.open_document(src.clone(), edited.clone());
    let Some(lsp::CompletionResponse::List(list)) = state.completion(&src, at(4, 11)) else { panic!("completion") };
    let item = list.items.iter().find(|i| i.label.contains("Export")).expect("item");
    let Some(lsp::CompletionTextEdit::Edit(e)) = &item.text_edit else { panic!() };
    assert_eq!(e.new_text, format!("dd:{REQ}?rel=${{1:implement}}"));
    // The content file of the target, for previews in the link search.
    let file = item.data.as_ref().and_then(|d| d["file"].as_str()).expect("data.file");
    assert!(file.starts_with("file://") && file.ends_with("10_Exp/text.md"), "{file}");
    // Also in Vue files (template and script comments).
    let vue = base.join("src/App.vue");
    write(&vue, "<template>\n  <!-- dd:\n</template>\n<script setup lang=\"ts\">\n// dd:\n</script>\n");
    state.open_document(vue.clone(), fs::read_to_string(&vue).unwrap());
    assert!(state.completion(&vue, at(1, 10)).is_some(), "vue template");
    assert!(state.completion(&vue, at(4, 5)).is_some(), "vue script");
    // No completion outside comments.
    state.open_document(src.clone(), format!("{code}let x = dd:"));
    assert!(state.completion(&src, at(4, 11)).is_none());

    // Editing the source updates the index (link removed → no backlink).
    state.open_document(src.clone(), "fn export() {}\n".into());
    assert!(state.references(&base.join("Spec/10_Exp/text.md"), at(0, 0)).is_empty());
    // A new file on disk is found through the watcher.
    let other = base.join("tests/export_test.py");
    write(&other, &format!("# dd:{REQ}?rel=verify\n"));
    assert!(state.files_changed(&[(other.clone(), false)]));
    let refs = state.references(&base.join("Spec/10_Exp/text.md"), at(0, 0));
    assert_eq!(refs.len(), 1);
    assert!(refs[0].uri.path().ends_with("export_test.py"));
}
