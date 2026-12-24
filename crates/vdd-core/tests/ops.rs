//! Phase-2 operations (copy, split/merge, split tables and lists, meta data,
//! templates, collections) executed on a small WorkingDir; the document must
//! stay free of DocDir errors and links must follow the changes.

use std::fs;
use std::path::{Path, PathBuf};

use vdd_core::ops::{self, MetaEdit, TemplateInfo};
use vdd_core::structure::{apply, Placement};
use vdd_core::{check, CheckOptions, Severity, Workspace};

const B: &str = "urn:uuid:00000000-0000-4000-8000-00000000000b";
const NEXT: &str = "urn:uuid:00000000-0000-4000-8000-0000000000a2";
const TBL: &str = "urn:uuid:00000000-0000-4000-8000-0000000000a3";

fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn fragment(dir: &Path, urn: &str, files: &[(&str, &str)]) {
    write(&dir.join("name.txt"), &format!("{urn}\n"));
    for (f, t) in files {
        write(&dir.join(f), t);
    }
}

/// A small article in a fresh temp directory.
fn fixture(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("vdd-ops-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let doc = base.join("Doc");
    fragment(&doc, "urn:uuid:00000000-0000-4000-8000-000000000001", &[("type.txt", "article\n"), ("text.md", "# Doc\n")]);
    fragment(
        &doc.join("10_Intro"),
        "urn:uuid:00000000-0000-4000-8000-0000000000a1",
        &[("text.md", &format!("# Intro\n\nErster Absatz [][B].\n\nZweiter Absatz.\n\n[B]: dd:{B}\n"))],
    );
    fragment(&doc.join("20_Next"), NEXT, &[("text.md", "Folgetext.\n"), ("relations.list", &format!("dd:{B}?rel=see\n"))]);
    fragment(&doc.join("30_Tbl"), TBL, &[("text.csv", "H1,H2\nA,B\nC,D\n,\nTitel,\n")]);
    fragment(
        &doc.join("40_List"),
        "urn:uuid:00000000-0000-4000-8000-0000000000a4",
        &[("text.md", &format!("Einleitung:\n\n- Eins\n- Zwei [][B]\n\n[B]: dd:{B}\n"))],
    );
    fragment(&doc.join("50_B"), B, &[("text.md", "# B\n")]);
    fragment(
        &doc.join("60_Ref"),
        "urn:uuid:00000000-0000-4000-8000-0000000000a6",
        &[("text.md", &format!("Siehe [][N].\n\n[N]: dd:{NEXT}\n"))],
    );
    base
}

fn errors(ws: &Workspace) -> Vec<String> {
    check(ws, &CheckOptions::default())
        .into_iter()
        .filter(|d| d.severity == Severity::Error || d.code.ends_with("unresolved"))
        .map(|d| format!("{}: {} ({})", d.path.display(), d.message, d.code))
        .collect()
}

fn by_alias(ws: &Workspace, alias: &str) -> usize {
    ws.fragments.iter().position(|f| f.alias == alias).unwrap_or_else(|| panic!("{alias}"))
}

fn text(p: &Path) -> String {
    fs::read_to_string(p).unwrap()
}

#[test]
fn split_and_merge_keep_urns_and_links() {
    let base = fixture("split");
    let doc = base.join("Doc");
    let lineage = base.join(".vdd/lineage.jsonl");
    let ws = Workspace::open(&base);

    // Split: the first part keeps the URN and its reference definition.
    let plan = ops::plan_split(&ws, by_alias(&ws, "Intro"), "# Intro\n\nErster Absatz [][B].", "Zweiter Absatz.", true, Some(lineage.clone())).unwrap();
    apply(&plan).unwrap();
    assert_eq!(text(&doc.join("10_Intro/text.md")), format!("# Intro\n\nErster Absatz [][B].\n\n[B]: dd:{B}\n"));
    let new_dir = plan.focus.clone().unwrap();
    assert!(new_dir.ends_with("15_ZwtrAbstz"), "{new_dir:?}");
    assert_eq!(text(&new_dir.join("text.md")), "Zweiter Absatz.\n");
    assert!(text(&new_dir.join("relations.list")).contains("rel=split-from"));
    assert!(text(&lineage).contains("\"op\":\"split\""));

    // Merge "Folgetext" into the split part: links to it follow (LIN-002).
    let ws = Workspace::open(&base);
    let plan = ops::plan_merge(&ws, by_alias(&ws, "ZwtrAbstz"), None, Some(lineage.clone())).unwrap();
    apply(&plan).unwrap();
    assert!(!doc.join("20_Next").exists());
    assert_eq!(text(&new_dir.join("text.md")), "Zweiter Absatz.\n\nFolgetext.\n");
    let merged_urn = text(&new_dir.join("name.txt")).trim().to_string();
    assert!(text(&doc.join("60_Ref/text.md")).contains(&merged_urn));
    assert!(text(&new_dir.join("relations.list")).contains(&format!("dd:{B}?rel=see")));
    // The lineage log names the successor of the merged fragment (LIN-003).
    let succ = ops::lineage_successors(&text(&lineage));
    assert_eq!(succ[NEXT], vec![merged_urn]);

    let ws = Workspace::open(&base);
    assert_eq!(errors(&ws), Vec::<String>::new());
}

#[test]
fn tables_and_lists_round_trip() {
    let base = fixture("tables");
    let doc = base.join("Doc");
    let ws = Workspace::open(&base);

    // CSV table → split table with one fragment per row.
    apply(&ops::plan_split_table(&ws, by_alias(&ws, "Tbl")).unwrap()).unwrap();
    assert!(!doc.join("30_Tbl/text.csv").exists());
    assert!(text(&doc.join("30_Tbl/text.txt")).contains("<caption>Titel</caption>"));
    assert_eq!(text(&doc.join("30_Tbl/02/text.row.csv")), "C,D\n");
    let row = text(&doc.join("30_Tbl/02/name.txt")).trim().to_string();
    // A link to a row …
    let refp = doc.join("60_Ref/text.md");
    write(&refp, &format!("Siehe [][N] und [][R].\n\n[N]: dd:{NEXT}\n[R]: dd:{row}\n"));
    let ws = Workspace::open(&base);
    assert_eq!(errors(&ws), Vec::<String>::new());

    // … points to the table after joining it again.
    apply(&ops::plan_join_table(&ws, by_alias(&ws, "Tbl"), None).unwrap()).unwrap();
    assert_eq!(text(&doc.join("30_Tbl/text.csv")), "H1,H2\nA,B\nC,D\n,\nTitel,\n");
    assert!(!doc.join("30_Tbl/01").exists());
    assert!(text(&refp).contains(&format!("[R]: dd:{TBL}")));

    // List → split list → list gives the original text.
    let ws = Workspace::open(&base);
    let before = text(&doc.join("40_List/text.md"));
    apply(&ops::plan_split_list(&ws, by_alias(&ws, "List")).unwrap()).unwrap();
    assert_eq!(text(&doc.join("40_List/text.md")), "Einleitung:\n\n<ul><li data-dd-placeholder=\"subfragments\"/></ul>\n");
    assert_eq!(text(&doc.join("40_List/20_Zwei/text.md")), format!("Zwei [][B]\n\n[B]: dd:{B}\n"));
    assert_eq!(text(&doc.join("40_List/20_Zwei/type.txt")), "li\n");
    let ws = Workspace::open(&base);
    assert_eq!(errors(&ws), Vec::<String>::new());
    apply(&ops::plan_join_list(&ws, by_alias(&ws, "List"), None).unwrap()).unwrap();
    assert_eq!(text(&doc.join("40_List/text.md")), before);

    let ws = Workspace::open(&base);
    assert_eq!(errors(&ws), Vec::<String>::new());
}

#[test]
fn meta_copy_and_annotations() {
    let base = fixture("meta");
    let doc = base.join("Doc");
    let ws = Workspace::open(&base);
    let b = by_alias(&ws, "B");

    let mut edit = MetaEdit::default();
    edit.fields.insert("shortText".into(), serde_json::json!("Ziel: B"));
    edit.fields.insert("view".into(), serde_json::json!(["intern", "extern"]));
    edit.item_type = Some("figure".into());
    edit.classes = Some(vec!["wide".into()]);
    apply(&ops::plan_meta(&ws, b, &edit).unwrap()).unwrap();
    assert_eq!(text(&doc.join("50_B/meta.yaml")), "shortText: \"Ziel: B\"\nview:\n  - intern\n  - extern\n");
    assert_eq!(text(&doc.join("50_B/type.txt")), "figure\n");
    let ws = Workspace::open(&base);
    assert_eq!(ws.get(b).meta_list("view"), vec!["intern", "extern"]);
    // Removing fields and files.
    let mut edit = MetaEdit::default();
    edit.fields.insert("view".into(), serde_json::Value::Null);
    edit.item_type = Some(String::new());
    apply(&ops::plan_meta(&ws, b, &edit).unwrap()).unwrap();
    assert_eq!(text(&doc.join("50_B/meta.yaml")), "shortText: \"Ziel: B\"\n");
    assert!(!doc.join("50_B/type.txt").exists());

    // Copy: new directory and new URNs.
    let ws = Workspace::open(&base);
    let plan = ops::plan_copy(&ws, by_alias(&ws, "B"), by_alias(&ws, "B"), Placement::After).unwrap();
    apply(&plan).unwrap();
    let copy = plan.focus.unwrap();
    assert!(copy.ends_with("55_B2"), "{copy:?}");
    assert_ne!(text(&copy.join("name.txt")), text(&doc.join("50_B/name.txt")));

    // Annotation as a comment.
    let ws = Workspace::open(&base);
    let plan = ops::plan_annotation(&ws, by_alias(&ws, "B"), "Bitte prüfen.", false, Some("Kim: O'Neil")).unwrap();
    apply(&plan).unwrap();
    let dir = plan.creates[0].path.parent().unwrap().to_path_buf();
    assert_eq!(text(&dir.join("text.md")), "Bitte prüfen.\n");
    // Named after the time with a random suffix; valid on Windows, too.
    let name = dir.file_name().unwrap().to_str().unwrap();
    assert!(regex::Regex::new(r"^@Note_\d{8}T\d{6}Z-[0-9a-f]{4}$").unwrap().is_match(name), "{name}");

    // Two branches comment the same fragment: no common file (COL-005).
    let id = by_alias(&ws, "B");
    let paths: std::collections::HashSet<_> = (0..20)
        .flat_map(|_| ops::plan_annotation(&ws, id, "x", false, None).unwrap().creates)
        .map(|c| c.path)
        .collect();
    assert!(paths.len() > 36, "names differ within a second: {}", paths.len());

    // Older comments keep their name and come first; author and time are read.
    for (n, t) in [("@Note", "Alt 1\n"), ("@Note2", "Alt 2\n")] {
        fs::create_dir_all(doc.join("50_B").join(n)).unwrap();
        fs::write(doc.join("50_B").join(n).join("text.md"), t).unwrap();
    }
    let ws = Workspace::open(&base);
    let model = vdd_core::document::document_model(&ws, ws.get(by_alias(&ws, "B")).parent.unwrap(), "de");
    let notes = &model.fragments.iter().find(|f| f.alias == "B").unwrap().annotations;
    assert_eq!(notes.iter().map(|a| a.text.trim()).collect::<Vec<_>>(), ["Alt 1", "Alt 2", "Bitte prüfen."]);
    assert_eq!(notes[2].author.as_deref(), Some("Kim: O'Neil"));
    let date = notes[2].date.as_deref().unwrap();
    assert_eq!(date.chars().filter(|c| !"-:".contains(*c)).collect::<String>(), name[6..22]);
    assert_eq!((&notes[0].author, &notes[0].date), (&None, &None));

    let ws = Workspace::open(&base);
    assert_eq!(errors(&ws), Vec::<String>::new());
}

#[test]
fn templates_and_collections() {
    let base = fixture("tpl");
    let coll = base.join("Coll");
    apply(&ops::plan_new_collection(&coll, "Demo").unwrap()).unwrap();

    // A template with a title variable and the requirement schema.
    let tdir = base.join("templates/Spec");
    fragment(&tdir, "urn:uuid:00000000-0000-4000-8000-0000000000f1", &[("text.md", "# {{title}}\n"), ("template.json", "{\"name\":\"Spec\",\"schemas\":[\"req\"]}\n")]);
    fragment(&tdir.join("10_Req"), "urn:uuid:00000000-0000-4000-8000-0000000000f2", &[("text.md", "# Anforderungen\n")]);
    let templates = ops::list_templates(&base.join("templates"), true);
    assert_eq!(templates.len(), 1);
    let t: &TemplateInfo = &templates[0];

    apply(&ops::plan_from_template(t, &coll, "MySpec", "Meine Spezifikation").unwrap()).unwrap();
    let art = coll.join("MySpec");
    assert_eq!(text(&art.join("text.md")), "# Meine Spezifikation\n");
    assert_eq!(text(&art.join("type.txt")), "article\n");
    assert!(!art.join("template.json").exists());
    assert_ne!(text(&art.join("10_Req/name.txt")), text(&tdir.join("10_Req/name.txt")));
    let flake = text(&coll.join("flake.nix"));
    assert!(flake.contains("MySpec = dd.pipeline.env { dname = \"MySpec\"; src = wrapDir ./MySpec; schemas = [ ./schemas/req.meta.item.rnc ]; pipelineOverlays = [ extraStages ]; };"), "{flake}");
    assert!(coll.join("schemas/req.meta.item.rnc").is_file());
    // The lock pins the same DocDir as VisualDocDir (offline builds, ENV-001).
    assert!(text(&coll.join("flake.lock")).contains(vdd_core::DOCDIR_COMMIT));
    assert_eq!(text(&coll.join("flake.lock")), text(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/collection.flake.lock")));

    // Templates are not part of the workspace.
    assert!(!Workspace::discover(&base).iter().any(|r| r.starts_with(base.join("templates"))));

    // Save as project template: the root heading becomes the title variable.
    let ws = Workspace::open(&coll);
    let id = ws.fragments.iter().position(|f| f.alias == "MySpec").unwrap();
    apply(&ops::plan_save_template(&ws, id, &base.join(".vdd/templates"), "Meine Vorlage", "Test").unwrap()).unwrap();
    let saved = base.join(".vdd/templates/MeineVorlage");
    assert_eq!(text(&saved.join("text.md")), "# {{title}}\n");
    assert!(text(&saved.join("template.json")).contains("\"Meine Vorlage\""));
}

/// STR-017: a document copied into a collection is reported and registered
/// in the collection's flake.nix, with the meta schemas it uses.
#[test]
fn copied_document_is_registered() {
    let base = fixture("register");
    let coll = base.join("Coll");
    apply(&ops::plan_new_collection(&coll, "Demo").unwrap()).unwrap();
    // Copied in by hand, nested one level, with a requirement field.
    let doc = coll.join("Specs/BestPractice");
    fragment(&doc, "urn:uuid:00000000-0000-4000-8000-0000000000c1", &[("type.txt", "article\n"), ("text.md", "# Best Practice\n")]);
    fragment(&doc.join("10_Req"), "urn:uuid:00000000-0000-4000-8000-0000000000c2", &[("text.md", "Soll.\n"), ("meta.yaml", "req:status: draft\n")]);

    let ws = Workspace::open(&coll);
    let art = ws.fragments.iter().position(|f| f.alias == "BestPractice").unwrap();
    let reg = ops::registration(&doc, "BestPractice").unwrap();
    assert!(!reg.registered);
    assert_eq!(reg.flake, coll.join("flake.nix"));
    let warn: Vec<_> = check(&ws, &CheckOptions::default()).into_iter().filter(|d| d.code == "document-unregistered").collect();
    assert_eq!(warn.len(), 1, "{warn:?}");
    assert_eq!(warn[0].path, doc.join("type.txt"));
    assert!(vdd_core::document::document_model(&ws, art, "de").unregistered);

    apply(&ops::plan_register_document(&ws, art).unwrap()).unwrap();
    let flake = text(&coll.join("flake.nix"));
    assert!(
        flake.contains("BestPractice = dd.pipeline.env { dname = \"BestPractice\"; src = wrapDir ./Specs/BestPractice; schemas = [ ./schemas/req.meta.item.rnc ]; pipelineOverlays = [ extraStages ]; };"),
        "{flake}"
    );
    assert!(coll.join("schemas/req.meta.item.rnc").is_file());
    assert!(ops::registration(&doc, "BestPractice").unwrap().registered);
    let ws = Workspace::open(&coll);
    assert!(!check(&ws, &CheckOptions::default()).iter().any(|d| d.code == "document-unregistered"));
    let err = ops::plan_register_document(&ws, art).unwrap_err();
    assert!(err.contains("already registered"), "{err}");

    // Outside a collection maintained by VisualDocDir: nothing to report.
    assert!(ops::registration(&base.join("Doc"), "Doc").is_none());
}

/// Entries written by hand count as registered (STR-017).
#[test]
fn registered_documents_of_hand_written_flakes() {
    let flake = "# vdd:documents:begin (maintained by VisualDocDir)\n      documents = {\n        A = dd.pipeline.env { dname = \"A\"; src = wrapDir ./A; };\n        # Old = x;\n        B = dd.pipeline.env {\n          dname = \"B\";\n          src = wrapDir ./B; # c\n          schemas = [ ./x.rnc ];\n        };\n        \"10-C\" = x;\n        inherit D E;\n        inherit (other) F;\n      };\n      # vdd:documents:end\n";
    assert_eq!(ops::registered_documents(flake).unwrap(), ["A", "B", "10-C", "D", "E", "F"]);
    assert_eq!(ops::registered_documents(&ops::collection_flake("X")).unwrap(), Vec::<String>::new());
    assert!(ops::registered_documents("{ outputs = x; }").is_none());
}

/// SCH-005: every shipped template yields a document without DocDir errors.
#[test]
fn shipped_templates_are_valid() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let templates = ops::list_templates(&repo.join("templates"), true);
    let names: Vec<&str> = templates.iter().map(|t| t.name.as_str()).collect();
    for expected in ["Anforderungsspezifikation", "Schnittstellenbeschreibung", "Testspezifikation", "Technische Notiz"] {
        assert!(names.contains(&expected), "{expected} missing in {names:?}");
    }
    let base = std::env::temp_dir().join(format!("vdd-ops-shipped-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    for (i, t) in templates.iter().enumerate() {
        apply(&ops::plan_from_template(t, &base, &format!("Doc{i}"), &format!("Titel {i}")).unwrap()).unwrap();
    }
    let ws = Workspace::open(&base);
    assert_eq!(ws.root_fragments.len(), templates.len());
    let opts = CheckOptions { schema: Some(vdd_core::MetaSchema::builtin()), ..Default::default() };
    let problems: Vec<String> = check(&ws, &opts)
        .into_iter()
        .filter(|d| d.severity != Severity::Info)
        .map(|d| format!("{}: {} ({})", d.path.display(), d.message, d.code))
        .collect();
    assert_eq!(problems, Vec::<String>::new());
    // Links inside a template point to the new copies.
    let trace = ws.fragments.iter().find(|f| f.dir.ends_with("40_Vrflgbrkt/10_Tbl")).unwrap();
    assert!(trace.relations.iter().all(|l| ws.resolve(&l.uri).is_some()));
}

/// STR-005, REF-004: relations are added and removed in relations.list or
/// relations.json; meta.json is written as JSON.
#[test]
fn relations_and_meta_json() {
    let base = fixture("rel");
    let doc = base.join("Doc");
    let ws = Workspace::open(&base);
    let b = by_alias(&ws, "B");
    let next = format!("dd:{NEXT}?rel=refine");
    apply(&ops::plan_relations(&ws, b, std::slice::from_ref(&next), &[]).unwrap()).unwrap();
    assert_eq!(text(&doc.join("50_B/relations.list")), format!("{next}\n"));
    let ws = Workspace::open(&base);
    assert_eq!(ws.get(b).relations.len(), 1);
    apply(&ops::plan_relations(&ws, b, &[], std::slice::from_ref(&next)).unwrap()).unwrap();
    assert!(!doc.join("50_B/relations.list").exists());

    // relations.json (list of URIs) and meta.json.
    write(&doc.join("60_Ref/relations.json"), &format!("[\n  \"dd:{B}?rel=see\"\n]\n"));
    write(&doc.join("60_Ref/meta.json"), "{\n  \"date\": \"2019-01-01\"\n}\n");
    let ws = Workspace::open(&base);
    let r = by_alias(&ws, "Ref");
    apply(&ops::plan_relations(&ws, r, std::slice::from_ref(&next), &[format!("dd:{B}?rel=see")]).unwrap()).unwrap();
    assert_eq!(text(&doc.join("60_Ref/relations.json")), format!("[\n  \"{next}\"\n]\n"));
    let mut edit = MetaEdit::default();
    edit.fields.insert("shortText".into(), serde_json::json!("Verweis"));
    apply(&ops::plan_meta(&ws, r, &edit).unwrap()).unwrap();
    assert_eq!(text(&doc.join("60_Ref/meta.json")), "{\n  \"date\": \"2019-01-01\",\n  \"shortText\": \"Verweis\"\n}\n");
    let ws = Workspace::open(&base);
    assert_eq!(errors(&ws), Vec::<String>::new());
}

/// The documents in the CI build with the action of the DocDir VisualDocDir
/// supports; docdir.toml describes every document of `doc/` (DOC-006).
///
/// dd:urn:uuid:c87dffe1-3c10-43f2-adaf-0ecbac38a50a?rel=verify
#[test]
fn docs_workflow_uses_the_supported_docdir() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(text(&repo.join(".github/workflows/docs.yml")).contains("uses: ./.github/actions/docdir "), "docs.yml does not use the pinned DocDir");
    let action = text(&repo.join(".github/actions/docdir/action.yml"));
    assert!(action.contains(&format!("uses: sandroro/DocDir@{} ", vdd_core::DOCDIR_COMMIT)), "the action uses another DocDir");
    let config = text(&repo.join("docdir.toml"));
    for e in std::fs::read_dir(repo.join("doc")).unwrap().flatten().filter(|e| e.path().join("name.txt").is_file()) {
        let src = format!("src = \"doc/{}\"", e.file_name().to_string_lossy());
        assert!(config.contains(&src), "docdir.toml: {src} is missing");
    }
}

/// The lock of new collections pins the same DocDir and nixpkgs as the
/// repository's flake.lock, which builds VisualDocDir's own documents and
/// fills the offline image (ENV-001, ENV-002).
#[test]
fn collection_lock_matches_the_repository_lock() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |p: &Path| -> serde_json::Value { serde_json::from_str(&text(p)).unwrap() };
    let coll = read(&crate_dir.join("src/collection.flake.lock"));
    let repo = read(&crate_dir.join("../../flake.lock"));
    let node = |lock: &serde_json::Value, name: &str| lock["nodes"][name].clone();
    // Name of the node an input of `parent` points to.
    let input = |lock: &serde_json::Value, parent: &str, name: &str| lock["nodes"][parent]["inputs"][name].as_str().unwrap().to_string();
    let (cd, rd) = (input(&coll, "root", "docdir"), input(&repo, "root", "docdir"));
    assert_eq!(node(&coll, &cd)["locked"], node(&repo, &rd)["locked"], "docdir differs");
    assert!(node(&repo, &rd)["locked"]["rev"].as_str() == Some(vdd_core::DOCDIR_COMMIT));
    let (cn, rn) = (input(&coll, &cd, "nixpkgs"), input(&repo, &rd, "nixpkgs"));
    assert_eq!(node(&coll, &cn)["locked"], node(&repo, &rn)["locked"], "DocDir's nixpkgs differs");
    // Collections follow DocDir's nixpkgs and have no further inputs.
    assert_eq!(coll["nodes"]["root"]["inputs"]["nixpkgs"], serde_json::json!(["docdir", "nixpkgs"]));
    assert_eq!(coll["nodes"].as_object().unwrap().len(), 3);
}

/// dd:urn:uuid:8000bc4e-87a1-4255-8862-a7871eb6b65e?rel=verify
#[test]
fn table_problems_are_reported_and_repaired() {
    let base = std::env::temp_dir().join(format!("vdd-table-check-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let tbl = base.join("Doc/10_Tbl");
    fs::create_dir_all(&tbl).unwrap();
    fs::write(base.join("Doc/name.txt"), "urn:uuid:00000000-0000-4000-8000-000000000001").unwrap();
    fs::write(base.join("Doc/type.txt"), "article").unwrap();
    fs::write(base.join("Doc/text.md"), "# T\n").unwrap();
    fs::write(tbl.join("name.txt"), "urn:uuid:00000000-0000-4000-8000-000000000002").unwrap();
    fs::write(tbl.join("text.csv"), "Größe,B\n1,2\nü\n").unwrap();
    let ws = Workspace::open(&base);
    let opts = vdd_core::CheckOptions { lang: "de".into(), ..Default::default() };
    let found: Vec<_> = vdd_core::check(&ws, &opts).into_iter().filter(|d| d.code.starts_with("csv-")).collect();
    assert_eq!(found.len(), 1, "{found:?}");
    let (start, end) = found[0].range.unwrap();
    assert_eq!((start.line, start.col_utf16, end.line, end.col_utf16), (2, 0, 2, 1));
    apply(&ops::plan_repair_tables(&ws, by_alias(&ws, "Tbl")).unwrap()).unwrap();
    assert_eq!(fs::read_to_string(tbl.join("text.csv")).unwrap(), "Größe,B\n1,2\nü,\n");
    let ws = Workspace::open(&base);
    assert!(vdd_core::check(&ws, &opts).iter().all(|d| !d.code.starts_with("csv-")));
    assert!(ops::plan_repair_tables(&ws, by_alias(&ws, "Tbl")).is_err());
    let _ = fs::remove_dir_all(&base);
}
