//! Jira import set-up in a collection (IMP-005) and display of imported
//! WorkingDirs (IMP-004).

use std::fs;
use std::path::{Path, PathBuf};

use vdd_core::document::document_model;
use vdd_core::import::{self, ImportSpec, Storage};
use vdd_core::ops;
use vdd_core::structure::apply;
use vdd_core::Workspace;

fn base(name: &str) -> PathBuf {
    let b = std::env::temp_dir().join(format!("vdd-import-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&b);
    fs::create_dir_all(&b).unwrap();
    b
}

fn text(p: &Path) -> String {
    fs::read_to_string(p).unwrap()
}

fn write(p: &Path, t: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, t).unwrap();
}

fn spec(alias: &str, storage: Storage) -> ImportSpec {
    ImportSpec { kind: "jira".into(), alias: alias.into(), title: "Jira-Vorgänge".into(), storage, parent: None, repo_url: None, module: None }
}

#[test]
fn import_in_new_collection() {
    let coll = base("new").join("Coll");
    apply(&ops::plan_new_collection(&coll, "Demo").unwrap()).unwrap();

    let mut s = spec("JiraDemo", Storage::Branch);
    s.repo_url = Some("git+https://scm.example/p/r.git".into());
    apply(&import::plan_import(&coll, &s).unwrap()).unwrap();
    apply(&import::plan_import(&coll, &spec("Ops", Storage::Local)).unwrap()).unwrap();

    let flake = text(&coll.join("flake.nix"));
    assert!(flake.contains("outputs = { self, nixpkgs, docdir, ... }@inputs:"), "{flake}");
    assert!(flake.contains("    jira-JiraDemo = { url = \"git+https://scm.example/p/r.git?ref=data/jira-JiraDemo\"; flake = false; }; # vdd:import branch\n"), "{flake}");
    assert!(flake.contains("    jira-Ops = { url = \"path:./.vdd/import/Ops/data\"; flake = false; }; # vdd:import local\n"), "{flake}");
    assert!(flake.contains("JiraDemo = vddImport.jira { name = \"JiraDemo\"; src = ./imports/JiraDemo; data = inputs.jira-JiraDemo; };"), "{flake}");
    assert_eq!(flake.matches("vddImport = import ./nix/vdd-import.nix").count(), 1, "{flake}");
    // The import inputs stay inside the markers, in order.
    let begin = flake.find("# vdd:imports:begin").unwrap();
    let end = flake.find("# vdd:imports:end").unwrap();
    assert!(begin < flake.find("jira-JiraDemo =").unwrap() && flake.find("jira-Ops =").unwrap() < end);

    let frame = coll.join("imports/JiraDemo");
    assert!(text(&frame.join("text.md.in")).starts_with("# Jira-Vorgänge\n"));
    assert!(text(&frame.join("@origin/meta.json.in")).contains("@@URL@@"));
    assert!(text(&frame.join("name.txt")).starts_with("urn:uuid:"));
    assert_eq!(text(&coll.join("nix/vdd-import.nix")), import::IMPORT_NIX.replace("\r\n", "\n"));
    assert!(text(&coll.join(".gitignore")).lines().any(|l| l == ".vdd/import/"));

    // Same alias twice is refused.
    assert!(import::plan_import(&coll, &spec("JiraDemo", Storage::Local)).is_err());

    // Frames are no documents of the workspace but are found as imports.
    assert!(Workspace::discover(&coll).iter().all(|r| !r.starts_with(coll.join("imports"))));
    let found = import::find_imports(&coll);
    assert_eq!(found.iter().map(|f| f.info.input.as_str()).collect::<Vec<_>>(), ["jira-JiraDemo", "jira-Ops"]);
    assert_eq!(found[0].info.storage, Storage::Branch);
    assert!(found[0].workdir.is_none());
}

#[test]
fn import_in_older_collection() {
    // Collections created before 0.10 have no import markers.
    let coll = base("old");
    let old = ops::collection_flake("Alt")
        .replace("    # Imported data (IMP-005), maintained by VisualDocDir.\n    # vdd:imports:begin\n    # vdd:imports:end\n", "")
        .replace("{ self, nixpkgs, docdir, ... }@inputs", "{ self, nixpkgs, docdir }");
    assert!(!old.contains("vdd:imports") && !old.contains("@inputs"));
    write(&coll.join("flake.nix"), &old);
    write(&coll.join(".gitignore"), "result*");
    apply(&import::plan_import(&coll, &spec("J", Storage::Volume)).unwrap()).unwrap();
    let flake = text(&coll.join("flake.nix"));
    assert!(flake.contains("outputs = { self, nixpkgs, docdir, ... }@inputs:"), "{flake}");
    assert!(flake.contains("# vdd:imports:begin\n    jira-J = { url = \"path:./.vdd/import/J/data\"; flake = false; }; # vdd:import volume\n    # vdd:imports:end"), "{flake}");
    assert_eq!(text(&coll.join(".gitignore")), "result*\n.vdd/import/\n");
    // A flake not maintained by VisualDocDir is refused.
    let other = base("other");
    write(&other.join("flake.nix"), "{ outputs = { self }: { }; }\n");
    assert!(import::plan_import(&other, &spec("J", Storage::Local)).is_err());
}

/// Imported issues (output of DocDir's import-jira) show their origin and are read only.
#[test]
fn imported_workdir_has_origin() {
    let coll = base("show");
    let wd = coll.join(".vdd/import/JiraDemo/workdir");
    write(&wd.join("name.txt"), "urn:jira:dummy");
    write(&wd.join("text.md"), "# JIRA batch container (do not use this fragment)");
    let p = wd.join("DEMO");
    write(&p.join("name.txt"), "urn:jira:project:10000");
    write(&p.join("alias.txt"), "DEMO");
    write(&p.join("type.txt"), "article");
    write(&p.join("text.md"), "# Demo-Projekt");
    write(&p.join("@@origin/meta.json"), "{\"@xmlns:origin\":\"http://docdir.esg-gmbh.de/annotation/origin\",\"origin:url\":\"https://jira.example/projects/DEMO\"}");
    let i = p.join("0000010001_1");
    write(&i.join("name.txt"), "urn:jira:issue:10001");
    write(&i.join("text.md"), "# Anmeldung mit Client-Zertifikat");
    write(&i.join("meta.json"), "{\"shortName\":\"DEMO-1\",\"jira:status\":\"In Arbeit\"}");
    write(&i.join("@origin/meta.json"), "{\"@xmlns:origin\":\"http://docdir.esg-gmbh.de/annotation/origin\",\"origin:url\":\"https://jira.example/browse/DEMO-1\"}");
    write(&i.join("1_Dscr/name.txt"), "urn:jira:issue:10001:dscr");
    write(&i.join("1_Dscr/text.jira"), "h2. Hintergrund\nText");

    let ws = Workspace::load(std::slice::from_ref(&wd));
    let article = ws.fragments.iter().position(|f| f.urn.as_deref() == Some("urn:jira:project:10000")).unwrap();
    let doc = document_model(&ws, article, "de");
    let issue = doc.fragments.iter().find(|f| f.urn.as_deref() == Some("urn:jira:issue:10001")).unwrap();
    assert_eq!(issue.origin.as_deref(), Some("https://jira.example/browse/DEMO-1"));
    assert!(issue.imported);
    assert!(issue.annotations.is_empty(), "origin is no comment");
    let project = doc.fragments.iter().find(|f| f.urn.as_deref() == Some("urn:jira:project:10000")).unwrap();
    assert_eq!(project.origin.as_deref(), Some("https://jira.example/projects/DEMO"));
}

/// DOORS (IMP-001, IMP-006): only the connection; DocDir's import-doors creates the document.
#[test]
fn doors_import_setup() {
    let coll = base("doors").join("Coll");
    apply(&ops::plan_new_collection(&coll, "Demo").unwrap()).unwrap();
    let mut s = spec("Lastenheft", Storage::Branch);
    s.kind = "doors".into();
    s.module = Some("/00013b04/".into());
    s.repo_url = Some("git+ssh://git@scm.example/p/r.git".into());
    apply(&import::plan_import(&coll, &s).unwrap()).unwrap();
    let flake = text(&coll.join("flake.nix"));
    assert!(flake.contains("    doors-Lastenheft = { url = \"git+ssh://git@scm.example/p/r.git?ref=data/doors-Lastenheft\"; flake = false; }; # vdd:import branch\n"), "{flake}");
    assert!(flake.contains("Lastenheft = vddImport.doors { name = \"Lastenheft\"; data = inputs.doors-Lastenheft; module = \"00013b04\"; };"), "{flake}");
    // Only the marker: no frame content of its own.
    let frame = coll.join("imports/Lastenheft");
    let files: Vec<_> = fs::read_dir(&frame).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(files, ["import.json"]);
    let found = import::find_imports(&coll);
    assert_eq!(found[0].info.module.as_deref(), Some("00013b04"));
    assert_eq!(found[0].info.kind, "doors");

    let mut bad = spec("X", Storage::Local);
    bad.kind = "doors".into();
    bad.module = Some("../etc".into());
    assert!(import::plan_import(&coll, &bad).is_err());
    let mut other = spec("Y", Storage::Local);
    other.kind = "polarion".into();
    assert!(import::plan_import(&coll, &other).is_err());
}
