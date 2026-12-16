//! Configuration folders (SCH-008), fragment types (SCH-009) and the create
//! dialog's insert with name and meta data (STR-015).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;
use vdd_core::config::{self, Origin};
use vdd_core::ops;
use vdd_core::structure::{apply, neighbour_fields, plan_insert_named, suggested_id, NewContent, Placement};
use vdd_core::{check, CheckOptions, Severity, Workspace};

fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn text(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// A repository with a document: a prefixed level and a numbered level.
fn fixture(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("vdd-types-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join(".git")).unwrap();
    let doc = base.join("Doc");
    write(&doc.join("name.txt"), "urn:uuid:00000000-0000-4000-8000-000000000001\n");
    write(&doc.join("type.txt"), "article\n");
    write(&doc.join("text.md"), "# Doc\n");
    write(&doc.join("10_Intro/name.txt"), "urn:uuid:00000000-0000-4000-8000-000000000002\n");
    write(&doc.join("10_Intro/text.md"), "# Einleitung\n");
    let req = doc.join("20_Req");
    write(&req.join("name.txt"), "urn:uuid:00000000-0000-4000-8000-000000000003\n");
    write(&req.join("text.md"), "# Anforderungen\n");
    write(&req.join("REQ-001!/name.txt"), "urn:uuid:00000000-0000-4000-8000-000000000004\n");
    write(&req.join("REQ-001!/meta.yaml"), "date: 2026-01-01\ntype: requirement\nshortText: Erste\nreq:status: approved\nreq:priority: must\n");
    write(&req.join("REQ-001!/text.md"), "Das System muss starten.\n");
    base
}

fn by_alias(ws: &Workspace, alias: &str) -> usize {
    ws.fragments.iter().position(|f| f.alias == alias).unwrap_or_else(|| panic!("{alias} not found"))
}

fn errors(ws: &Workspace) -> Vec<String> {
    check(ws, &CheckOptions::default())
        .into_iter()
        .filter(|d| d.severity == Severity::Error || d.code.ends_with("unresolved"))
        .map(|d| format!("{}: {} ({})", d.path.display(), d.message, d.code))
        .collect()
}

fn type_dir(dir: &Path, json: &str, files: &[(&str, &str)]) {
    write(&dir.join("type.json"), json);
    for (f, t) in files {
        write(&dir.join(f), t);
    }
}

/// SCH-008: project before include before personal before builtin; missing
/// folders and URLs are reported, not followed.
#[test]
fn configuration_folders_in_order() {
    let base = fixture("config");
    let shared = base.join("../vdd-types-shared-".to_string() + &std::process::id().to_string());
    let _ = fs::remove_dir_all(&shared);
    let personal = std::env::temp_dir().join(format!("vdd-types-personal-{}", std::process::id()));
    let builtin = std::env::temp_dir().join(format!("vdd-types-builtin-{}", std::process::id()));
    for d in [&shared, &personal, &builtin] {
        let _ = fs::remove_dir_all(d);
    }
    let rel_shared = format!("../{}", shared.file_name().unwrap().to_string_lossy());
    write(
        &base.join(".vdd/config.json"),
        &format!("{{\"include\": [\"{rel_shared}\", \"fehlt\", \"https://example.invalid/vdd\", \".vdd\"]}}\n"),
    );
    type_dir(&base.join(".vdd/types/Anforderung"), "{\"name\": \"Anforderung\", \"ask\": [\"shortText\"]}\n", &[("meta.yaml", "type: requirement\n")]);
    type_dir(&shared.join("types/Anforderung"), "{\"name\": \"Anforderung\"}\n", &[]);
    type_dir(&shared.join("types/Testfall"), "{\"name\": \"Testfall\"}\n", &[]);
    type_dir(&personal.join("types/Notiz"), "{\"name\": \"Notiz\", \"kind\": \"text\"}\n", &[]);
    type_dir(&builtin.join("types/Notiz"), "{\"name\": \"Notiz\"}\n", &[]);
    type_dir(&builtin.join("types/Kapitel"), "{}\n", &[("text.md", "# {{title}}\n")]);
    write(&builtin.join("Spec/template.json"), "{\"name\": \"Spec\"}\n");
    write(&shared.join("templates/Spec/template.json"), "{\"name\": \"Spec\"}\n");

    let cfg = config::resolve(&base, std::slice::from_ref(&personal), std::slice::from_ref(&builtin));
    let origins: Vec<Origin> = cfg.sources.iter().map(|s| s.origin).collect();
    assert_eq!(origins, [Origin::Project, Origin::Include, Origin::Personal, Origin::Builtin]);
    assert_eq!(cfg.warnings.len(), 2, "{:?}", cfg.warnings);
    assert!(cfg.warnings.iter().any(|w| w.contains("only local folders")));

    let types = config::types(&cfg);
    let names: Vec<(&str, Origin)> = types.iter().map(|t| (t.name.as_str(), t.origin)).collect();
    assert_eq!(
        names,
        [("Anforderung", Origin::Project), ("Testfall", Origin::Include), ("Notiz", Origin::Personal), ("Kapitel", Origin::Builtin)]
    );
    assert_eq!(types[0].meta.get("type"), Some(&json!("requirement")));
    // A heading in text.md makes a section type; the folder names an unnamed type.
    assert_eq!(types[3].kind, "section");
    let templates = config::templates(&cfg);
    assert_eq!(templates.len(), 1);
    assert_eq!(templates[0].origin, Origin::Include);

    // Types are not documents of the workspace.
    assert!(!Workspace::discover(&builtin).iter().any(|r| r.starts_with(builtin.join("types"))));
    for d in [&shared, &personal, &builtin] {
        let _ = fs::remove_dir_all(d);
    }
}

/// STR-015: default fields as in the neighbour, name and meta data as entered.
#[test]
fn insert_with_name_and_meta() {
    let base = fixture("named");
    let ws = Workspace::open(&base);
    let r1 = by_alias(&ws, "REQ-001");
    let fields = neighbour_fields(&ws, r1, Placement::After).unwrap();
    let keys: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["type", "shortText", "req:status", "req:priority"]);
    assert_eq!(fields[0].1, json!("requirement"));
    assert_eq!(fields[2].1, json!("draft"));
    assert_eq!(fields[3].1, serde_json::Value::Null);
    assert_eq!(suggested_id(&ws, r1, Placement::After).unwrap().as_deref(), Some("REQ-002"));
    assert_eq!(suggested_id(&ws, by_alias(&ws, "Intro"), Placement::After).unwrap(), None);

    let mut meta = BTreeMap::new();
    meta.insert("type".to_string(), json!("requirement"));
    meta.insert("shortText".to_string(), json!("Zweite: Anforderung"));
    meta.insert("req:status".to_string(), json!("draft"));
    meta.insert("req:priority".to_string(), json!(["should"]));
    meta.insert("req:rationale".to_string(), json!(""));
    let plan = plan_insert_named(&ws, r1, Placement::After, &NewContent::Text { markdown: String::new(), relations: vec![] }, Some("REQ-010"), Some(&meta)).unwrap();
    apply(&plan).unwrap();
    let dir = base.join("Doc/20_Req/REQ-010!");
    let m = text(&dir.join("meta.yaml"));
    assert!(m.starts_with("date: "), "{m}");
    assert!(m.contains("shortText: \"Zweite: Anforderung\"\n") && m.contains("req:priority:\n  - should\n") && !m.contains("rationale"), "{m}");

    // A chosen name on a prefixed level keeps the sort prefix; a used name is refused.
    let ws = Workspace::open(&base);
    let intro = by_alias(&ws, "Intro");
    let section = NewContent::Section { title: "Überblick".into() };
    let err = plan_insert_named(&ws, intro, Placement::After, &section, Some("Intro"), None).unwrap_err();
    assert!(err.contains("already used"), "{err}");
    assert!(plan_insert_named(&ws, intro, Placement::After, &section, Some("a/b"), None).is_err());
    apply(&plan_insert_named(&ws, intro, Placement::After, &section, Some("Ubrblck"), None).unwrap()).unwrap();
    assert_eq!(text(&base.join("Doc/15_Ubrblck/text.md")), "# Überblick\n");

    assert!(errors(&Workspace::open(&base)).is_empty(), "{:?}", errors(&Workspace::open(&base)));
}

/// SCH-009: a type's files and subfragments are copied with fresh URNs;
/// entered fields win over the type's defaults. Saving a fragment as type
/// leaves its URNs behind.
#[test]
fn insert_from_type_and_save_type() {
    let base = fixture("typed");
    let tdir = base.join(".vdd/types/Anforderung");
    type_dir(
        &tdir,
        "{\"name\": \"Anforderung\", \"kind\": \"text\", \"ask\": [\"shortText\", \"req:priority\"]}\n",
        &[
            ("meta.yaml", "type: requirement\nreq:status: draft\nreq:priority: could\n"),
            ("text.md", "Das System muss … ({{title}})\n"),
            ("10_Begr/meta.yaml", "date: \"{{date}}\"\n"),
            ("10_Begr/text.md", "Begründung zu {{alias}}.\n"),
        ],
    );
    let cfg = config::resolve(&base, &[], &[]);
    let ty = config::types(&cfg).into_iter().find(|t| t.name == "Anforderung").unwrap();
    assert_eq!(ty.origin, Origin::Project);

    let ws = Workspace::open(&base);
    let r1 = by_alias(&ws, "REQ-001");
    let mut fields = BTreeMap::new();
    fields.insert("shortText".to_string(), json!("Neustart"));
    fields.insert("req:priority".to_string(), json!("must"));
    let plan = ops::plan_insert_typed(&ws, r1, Placement::After, &NewContent::Text { markdown: String::new(), relations: vec![] }, None, &fields, &ty).unwrap();
    // Only text files: LSP clients (Vim) cannot create binary files.
    assert!(plan.creates.iter().all(|c| c.text.is_some()));
    apply(&plan).unwrap();
    let dir = base.join("Doc/20_Req/REQ-002!");
    let m = text(&dir.join("meta.yaml"));
    assert!(m.starts_with("date: ") && m.contains("type: requirement\n") && m.contains("req:status: draft\n") && m.contains("req:priority: must\n") && m.contains("shortText: Neustart\n"), "{m}");
    assert_eq!(text(&dir.join("text.md")), "Das System muss … (Neustart)\n");
    assert_eq!(text(&dir.join("10_Begr/text.md")), "Begründung zu REQ-002.\n");
    assert!(!text(&dir.join("10_Begr/meta.yaml")).contains('"'));
    assert!(text(&dir.join("10_Begr/name.txt")).starts_with("urn:uuid:"));
    assert!(!dir.join("type.json").exists());

    // Section types get the heading when the type has none.
    let ws = Workspace::open(&base);
    let sec = config::TypeInfo { name: "Kapitel".into(), dir: tdir.clone(), ..Default::default() };
    let plan = ops::plan_insert_typed(&ws, by_alias(&ws, "Intro"), Placement::After, &NewContent::Section { title: "Ziele".into() }, None, &BTreeMap::new(), &sec).unwrap();
    apply(&plan).unwrap();
    assert!(text(&base.join("Doc/15_Ziele/text.md")).starts_with("# Ziele\n\nDas System muss … (Ziele)"));
    assert!(errors(&Workspace::open(&base)).is_empty(), "{:?}", errors(&Workspace::open(&base)));

    // Save as type: no URNs, heading and date become variables.
    let ws = Workspace::open(&base);
    let req = by_alias(&ws, "Req");
    apply(&ops::plan_save_type(&ws, req, &base.join(".vdd/types"), "Anforderungsliste", "Liste").unwrap()).unwrap();
    let saved = base.join(".vdd/types/Anforderungsliste");
    assert_eq!(text(&saved.join("text.md")), "# {{title}}\n");
    assert!(!saved.join("name.txt").exists() && !saved.join("REQ-001!/name.txt").exists());
    assert!(text(&saved.join("REQ-001!/meta.yaml")).contains("date: \"{{date}}\""));
    let info = text(&saved.join("type.json"));
    assert!(info.contains("\"kind\": \"section\"") && info.contains("\"Anforderungsliste\""), "{info}");
    let again = config::types(&config::resolve(&base, &[], &[]));
    assert!(again.iter().any(|t| t.name == "Anforderungsliste" && t.kind == "section"));
    assert!(ops::plan_save_type(&ws, req, &base.join(".vdd/types"), "Anforderungsliste", "").is_err());
}

/// SCH-009: the shipped types are listed and yield fragments without DocDir errors.
#[test]
fn shipped_types_are_valid() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cfg = config::resolve(&std::env::temp_dir().join("vdd-no-repo"), &[], &[repo.join("templates")]);
    let types = config::types(&cfg);
    let names: Vec<&str> = types.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Anforderung", "Kapitel mit Einleitung", "Testfall"]);
    // Shipped document templates are still found next to the types.
    assert!(config::templates(&cfg).iter().any(|t| t.name == "Anforderungsspezifikation"));
    let base = fixture("shipped");
    for ty in &types {
        let ws = Workspace::open(&base);
        let content = if ty.kind == "section" { NewContent::Section { title: format!("Neu {}", ty.name) } } else { NewContent::Text { markdown: String::new(), relations: vec![] } };
        let mut fields = ty.meta.clone();
        fields.insert("shortText".into(), json!(format!("Kurz {}", ty.name)));
        let plan = ops::plan_insert_typed(&ws, by_alias(&ws, "REQ-001"), Placement::After, &content, None, &fields, ty).unwrap();
        apply(&plan).unwrap();
    }
    let ws = Workspace::open(&base);
    assert!(errors(&ws).is_empty(), "{:?}", errors(&ws));
    let diags: Vec<String> = check(&ws, &CheckOptions::default()).into_iter().filter(|d| d.severity == Severity::Warning).map(|d| format!("{} {}", d.code, d.message)).collect();
    assert!(diags.is_empty(), "{diags:?}");
}
