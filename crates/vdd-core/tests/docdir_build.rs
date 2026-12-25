//! WorkingDirs produced by VisualDocDir build with DocDir (NFR-003).
//!
//! Creates a collection with one document per shipped template and copies of
//! DocDir's own examples (`external/DocDir/doc/examples`), applies the
//! structure operations of the editor to every document (insert section,
//! text, table, diagram, annotation, relation, split, merge, move, copy,
//! delete), checks the result and builds every document with DocDir (stage
//! `html`) in Docker. Needs Docker with the `nixos/nix` image and the store
//! volume `vdd-nix`; therefore only on request:
//!
//!   VDD_DOCDIR_BUILD=1 cargo test -p vdd-core --test docdir_build -- --nocapture
//!
//! `VDD_DOCDIR_KEEP=1` keeps the collection for inspection; `VDD_DOCDIR_BUILD=check`
//! generates and checks the documents without building them.
//!
//! dd:urn:uuid:2de68669-fe2d-43a3-b346-d5b3acd35877?rel=implement

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use vdd_core::objects::{ObjectClass, OBJECT_TYPES};
use vdd_core::ops::{self, TemplateInfo};
use vdd_core::promote;
use vdd_core::structure::{self, apply, NewContent, Placement, Plan};
use vdd_core::{check, CheckOptions, FragmentId, MetaSchema, Severity, Workspace};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// DocDir examples that build with the plain pipeline (no own overlays).
const EXAMPLES: &[&str] = &["German", "PDFTmpl"];

fn run(what: &str, plan: Result<Plan, String>) {
    let plan = plan.unwrap_or_else(|e| panic!("{what}: {e}"));
    apply(&plan).unwrap_or_else(|e| panic!("{what}: {e}"));
}

fn by_urn(ws: &Workspace, urn: &str) -> FragmentId {
    ws.fragments.iter().find(|f| f.urn.as_deref() == Some(urn)).unwrap_or_else(|| panic!("{urn}")).id
}

/// URN of the fragment a plan created (`focus` holds its directory).
fn created_urn(plan: &Plan) -> String {
    let dir = plan.focus.clone().expect("focus");
    plan.creates
        .iter()
        .find(|c| c.path == dir.join("name.txt"))
        .and_then(|c| c.text.clone())
        .expect("name.txt of the new fragment")
        .trim()
        .to_string()
}

/// Runs the structure operations of the editor on one document.
fn edit_document(coll: &Path, alias: &str) {
    let lineage = Some(coll.join(".vdd/lineage.jsonl"));
    let open = || Workspace::open(coll);
    let ws = open();
    let root = *ws.root_fragments.iter().find(|r| ws.get(**r).dir == coll.join(alias)).expect("document root");
    let root_urn = ws.get(root).urn.clone().expect("root urn");
    // Anchor: the first subfragment, or the root itself for empty documents.
    let (anchor, placement) = match ws.get(root).children.first() {
        Some(c) => (*c, Placement::After),
        None => (root, Placement::FirstChild),
    };
    let anchor_urn = ws.get(anchor).urn.clone().expect("anchor urn");

    let plan = structure::plan_insert(&ws, anchor, placement, &NewContent::Section { title: "Neuer Abschnitt".into() }).unwrap();
    let section = created_urn(&plan);
    run("insert section", Ok(plan));

    let ws = open();
    let text = format!("Erster Absatz.\n\nZweiter Absatz mit [Verweis](dd:{root_urn}).\n");
    let plan = structure::plan_insert(&ws, by_urn(&ws, &section), Placement::LastChild, &NewContent::Text { markdown: text, relations: Vec::new() }).unwrap();
    let para = created_urn(&plan);
    run("insert text", Ok(plan));

    let ws = open();
    let s = by_urn(&ws, &section);
    run("insert table", structure::plan_insert(&ws, s, Placement::LastChild, &NewContent::Table { csv: "Größe,Wert\nA,1\nB,2\n".into() }));
    // Every format with the template of the insert menu: DocDir must draw it (NFR-010).
    for o in OBJECT_TYPES.iter().filter(|o| o.class == ObjectClass::Diagram) {
        let ws = open();
        let diagram = NewContent::Diagram { ext: o.ext.into(), source: o.template.into(), caption: format!("Diagramm {}", o.name) };
        run(o.name, structure::plan_insert(&ws, by_urn(&ws, &section), Placement::LastChild, &diagram));
    }
    let ws = open();
    run("annotation", ops::plan_annotation(&ws, by_urn(&ws, &section), "Bitte prüfen.", false, Some("Kim: Muster")));
    let ws = open();
    run("relation", ops::plan_relations(&ws, by_urn(&ws, &section), &[format!("dd:{anchor_urn}?rel=refine")], &[]));

    // Split the paragraph and merge it again.
    let ws = open();
    run("split", ops::plan_split(&ws, by_urn(&ws, &para), "Erster Absatz.\n", &format!("Zweiter Absatz mit [Verweis](dd:{root_urn}).\n"), true, lineage.clone()));
    let ws = open();
    run("merge", ops::plan_merge(&ws, by_urn(&ws, &para), None, lineage.clone()));

    // A table in the text becomes a fragment of its own (STR-018).
    let ws = open();
    let table = "| Spalte |\n| --- |\n| Wert |";
    let plan = structure::plan_insert(&ws, by_urn(&ws, &section), Placement::LastChild, &NewContent::Text { markdown: format!("Davor.\n\n{table}\n\nDanach.\n"), relations: Vec::new() }).unwrap();
    let mixed = created_urn(&plan);
    run("insert text with table", Ok(plan));
    let ws = open();
    let parts = promote::Parts { before: "Davor.".into(), object: table.into(), after: "Danach.".into() };
    let options = promote::Options { caption: "Werte".into(), ..Default::default() };
    run("promote table", promote::plan_promote(&ws, by_urn(&ws, &mixed), &parts, &options, &[], lineage.clone()));

    // Move the new section before its anchor (if it has a sibling), copy and delete the copy.
    let ws = open();
    if placement == Placement::After {
        run("move", structure::plan_move(&ws, by_urn(&ws, &section), by_urn(&ws, &anchor_urn), Placement::Before));
    }
    let ws = open();
    let s = by_urn(&ws, &section);
    let plan = ops::plan_copy(&ws, s, s, Placement::After).unwrap();
    let copy = created_urn(&plan);
    run("copy", Ok(plan));
    let ws = open();
    run("delete copy", structure::plan_delete(&ws, by_urn(&ws, &copy), &[], lineage));
}

/// Text files with CRLF from a Windows checkout of the submodule: DocDir needs LF.
fn normalize_line_endings(dir: &Path) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            normalize_line_endings(&p);
        } else if let Ok(t) = fs::read_to_string(&p) {
            if t.contains("\r\n") && !t.contains('\0') {
                fs::write(&p, t.replace("\r\n", "\n")).unwrap();
            }
        }
    }
}

#[test]
fn generated_working_dirs_build_with_docdir() {
    if std::env::var("VDD_DOCDIR_BUILD").is_err() {
        eprintln!("skipped: set VDD_DOCDIR_BUILD=1 (needs Docker, see the module comment)");
        return;
    }
    let repo = repo();
    let coll = std::env::temp_dir().join(format!("vdd-docdir-build-{}", std::process::id()));
    let _ = fs::remove_dir_all(&coll);
    fs::create_dir_all(&coll).unwrap();
    run("new collection", ops::plan_new_collection(&coll, "Roundtrip"));

    let mut aliases = Vec::new();
    for t in ops::list_templates(&repo.join("templates"), true) {
        let alias = t.dir.file_name().unwrap().to_string_lossy().replace(['-', ' '], "_");
        run(&format!("template {}", t.name), ops::plan_from_template(&t, &coll, &alias, &t.name));
        aliases.push(alias);
    }
    let examples = repo.join("external/DocDir/doc/examples");
    for ex in EXAMPLES {
        let t = TemplateInfo { name: (*ex).into(), description: String::new(), schemas: Vec::new(), dir: examples.join(ex), builtin: false, origin: Default::default() };
        if !t.dir.is_dir() {
            panic!("DocDir submodule not checked out: {}", t.dir.display());
        }
        let alias = format!("Bsp{ex}");
        run(&format!("example {ex}"), ops::plan_from_template(&t, &coll, &alias, ex));
        aliases.push(alias);
    }
    normalize_line_endings(&coll);

    for a in &aliases {
        edit_document(&coll, a);
    }

    // Own checks first: no errors in any document.
    let ws = Workspace::open(&coll);
    let opts = CheckOptions { schema: Some(MetaSchema::with_project_schemas(&[coll.join("schemas")])), ..Default::default() };
    let errors: Vec<_> = check(&ws, &opts).into_iter().filter(|d| d.severity == Severity::Error).collect();
    assert!(errors.is_empty(), "{errors:#?}");
    if std::env::var("VDD_DOCDIR_BUILD").as_deref() == Ok("check") {
        eprintln!("VDD_DOCDIR_BUILD=check: documents generated and checked, DocDir build skipped ({})", coll.display());
        return;
    }

    // DocDir builds every document.
    let script = format!(
        "set -e\ncp -r /src /work\nfind /work -type f -perm -u+x | while IFS= read -r f; do [ \"$(head -c 2 \"$f\")\" = \"#!\" ] || chmod a-x \"$f\"; done\ncd /work\nfailed=''\nfor a in {}; do\n  echo \"== $a\"\n  nix --extra-experimental-features 'nix-command flakes' --option sandbox false build \"path:/work#legacyPackages.x86_64-linux.doc.$a.html\" -L --out-link \"result-$a\" || failed=\"$failed $a\"\ndone\nif [ -n \"$failed\" ]; then echo \"FAILED:$failed\"; exit 1; fi\necho 'all documents built'\n",
        aliases.join(" ")
    );
    let status = Command::new("docker")
        .args(["run", "--rm", "-v", "vdd-nix:/nix", "-v"])
        .arg(format!("{}:/src:ro", coll.display()))
        .args(["nixos/nix", "sh", "-c", &script])
        .status()
        .expect("docker");
    if std::env::var("VDD_DOCDIR_KEEP").is_err() {
        let _ = fs::remove_dir_all(&coll);
    } else {
        eprintln!("kept: {}", coll.display());
    }
    assert!(status.success(), "DocDir build failed (see the output above)");
}
