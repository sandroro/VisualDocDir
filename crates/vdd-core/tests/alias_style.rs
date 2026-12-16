//! STR-013: naming style of directory names – detection, new names, check
//! and conversion of a whole document.

use std::fs;
use std::path::{Path, PathBuf};

use vdd_core::alias_style::{plan_restyle, style_of, AliasStyle};
use vdd_core::structure::{apply, plan_insert, NewContent, Placement};
use vdd_core::{check, CheckOptions, Workspace};

fn frag(dir: &Path, n: u32, text: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("name.txt"), format!("urn:uuid:00000000-0000-4000-8000-{n:012}")).unwrap();
    fs::write(dir.join("text.md"), text).unwrap();
}

/// A document in short forms with one name in full words (as in the editor before 0.13).
fn fixture() -> PathBuf {
    let base = std::env::temp_dir().join(format!("vdd-alias-style-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let doc = base.join("Spec");
    frag(&doc, 1, "# Spezifikation\n");
    fs::write(doc.join("type.txt"), "article").unwrap();
    frag(&doc.join("10_Ovrvw"), 2, "# Überblick\n");
    frag(&doc.join("20_Ppln"), 3, "# Pipeline\n");
    frag(&doc.join("20_Ppln/10_Lst"), 4, "Liste\n");
    frag(&doc.join("40_Rltns"), 7, "# Relationen\n");
    frag(&doc.join("50_Bschrbng"), 8, "# Beschreibung\n");
    frag(&doc.join("30_Mysupersection"), 5, "# Meine Obersektion\n");
    frag(&doc.join("30_Mysupersection/10_Erklaerung"), 6, "Text\n");
    base
}

#[test]
fn new_names_follow_the_document_and_deviations_are_converted() {
    let base = fixture();
    let ws = Workspace::open(&base);
    let article = ws.fragments.iter().find(|f| f.alias == "Spec").unwrap().id;
    assert_eq!(style_of(&ws, article), Some(AliasStyle::Short));

    // The check reports the full-word names with a suggestion.
    let warnings: Vec<String> = check(&ws, &CheckOptions::default()).into_iter().filter(|d| d.code == "alias-style").map(|d| d.message).collect();
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains("'30_Mysprsctn'")));

    // A new section gets a short form.
    let ppln = ws.fragments.iter().find(|f| f.alias == "Ppln").unwrap().id;
    let plan = plan_insert(&ws, ppln, Placement::After, &NewContent::Section { title: "Begriffe und Größen".into() }).unwrap();
    assert!(plan.focus.as_ref().unwrap().ends_with("25_BgrffUndGrssn"), "{:?}", plan.focus);

    // Whole document: children first, then parents; prefixes kept.
    let (plan, style) = plan_restyle(&ws, article, None).unwrap();
    assert_eq!(style, AliasStyle::Short);
    let names: Vec<String> = plan.renames.iter().map(|(_, to)| to.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["10_Erklrng", "30_Mysprsctn"]);
    apply(&plan).unwrap();
    let ws = Workspace::open(&base);
    assert!(check(&ws, &CheckOptions::default()).iter().all(|d| d.code != "alias-style"));
    assert!(base.join("Spec/30_Mysprsctn/10_Erklrng/name.txt").is_file());
    assert!(plan_restyle(&ws, ws.fragments.iter().find(|f| f.alias == "Spec").unwrap().id, None).unwrap().0.renames.is_empty());
}

/// `!` belongs to IDs; on a container without ID it is reported (Info), on
/// IDs and leaf sections it is not.
#[test]
fn alias_scope_on_containers_is_reported() {
    let base = std::env::temp_dir().join(format!("vdd-alias-scope-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let doc = base.join("Spec");
    frag(&doc, 1, "# Spezifikation\n");
    fs::write(doc.join("type.txt"), "article").unwrap();
    frag(&doc.join("40_Req!"), 2, "# Anforderungen\n");
    frag(&doc.join("40_Req!/REQ-001!"), 3, "Das System muss.\n");
    frag(&doc.join("40_Req!/REQ-001!/Img"), 4, "Detail\n");
    frag(&doc.join("50_Glssr!"), 5, "# Glossar\n");
    let ws = Workspace::open(&base);
    let found: Vec<String> = check(&ws, &CheckOptions::default())
        .into_iter()
        .filter(|d| d.code == "alias-scope-container")
        .map(|d| d.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(found, vec!["40_Req!".to_string()]);
    let _ = fs::remove_dir_all(&base);
}
