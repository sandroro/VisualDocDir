//! Diagrams the DocDir of a document does not draw are reported before the
//! build (CHK-005), whatever way another DocDir gets into the build.
//!
//! dd:urn:uuid:493f5b00-8f5c-4399-821d-061adc64c967?rel=verify

use std::fs;
use std::path::{Path, PathBuf};

use vdd_core::docdir::{release, usage, DocdirSettings, ATTRIBUTE};
use vdd_core::objects::{ObjectType, OBJECT_TYPES};
use vdd_core::{check, CheckOptions, Severity, Workspace, DOCDIR_COMMIT, DOCDIR_IMAGE};

const OLD: &str = "15770bd50c6582e5e28bd1d0a35ad0d393e83622"; // 1.1.0
const FORK: &str = "0123456789012345678901234567890123456789";

/// The first format that came with a later DocDir (1.2.0).
fn newer() -> &'static ObjectType {
    OBJECT_TYPES.iter().find(|o| o.since == Some("1.2.0")).unwrap()
}

fn lock(rev: &str) -> String {
    format!(r#"{{"nodes":{{"docdir":{{"locked":{{"type":"github","rev":"{rev}"}}}},"root":{{"inputs":{{"docdir":"docdir"}}}}}},"root":"root","version":7}}"#)
}

/// Source of a DocDir that draws `formats`.
fn docdir_source(dir: &Path, formats: &str) {
    let lib = dir.join("pkgs/compile-workdir/lib/redo");
    fs::create_dir_all(&lib).unwrap();
    fs::write(dir.join("flake.nix"), "{}").unwrap();
    fs::write(lib.join("default.do"), format!("function object {{\n  for ext in {formats}; do\n    x\n  done\n}}\n")).unwrap();
}

/// Collection with a document that holds a new and an old kind of diagram.
fn collection(name: &str, rev: Option<&str>) -> PathBuf {
    let base = std::env::temp_dir().join(format!("vdd-docdir-version-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let frag = |dir: PathBuf, n: u32, files: &[(String, &str)]| {
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("name.txt"), format!("urn:uuid:00000000-0000-4000-8000-{n:012}")).unwrap();
        for (f, t) in files {
            fs::write(dir.join(f), t).unwrap();
        }
    };
    let doc = base.join("Spec");
    frag(doc.clone(), 1, &[("type.txt".into(), "article"), ("text.md".into(), "# Spec\n")]);
    frag(doc.join("10_New"), 2, &[(format!("object.{}", newer().ext), newer().template)]);
    frag(doc.join("20_Old"), 3, &[(format!("object.{}", OBJECT_TYPES[0].ext), OBJECT_TYPES[0].template)]);
    fs::write(base.join("flake.nix"), "{}").unwrap();
    if let Some(r) = rev {
        fs::write(base.join("flake.lock"), lock(r)).unwrap();
    }
    base
}

fn nix() -> DocdirSettings {
    DocdirSettings { backend: "nix".into(), docker_image: "auto".into(), attribute: ATTRIBUTE.into(), ..Default::default() }
}

fn docker(image: &str) -> DocdirSettings {
    DocdirSettings { backend: "docker".into(), docker_image: image.into(), ..nix() }
}

fn with_override(s: DocdirSettings, reference: &str) -> DocdirSettings {
    DocdirSettings { extra_args: ["--show-trace", "--override-input", "docdir", reference].map(String::from).to_vec(), ..s }
}

/// Severity and message of `docdir-version`, always at the new diagram.
fn found(base: &Path, docdir: DocdirSettings) -> Option<(Severity, String)> {
    let ws = Workspace::open(base);
    let mut d: Vec<_> = check(&ws, &CheckOptions { lang: "de".into(), docdir, ..Default::default() }).into_iter().filter(|d| d.code == "docdir-version").collect();
    assert!(d.len() < 2, "{d:?}");
    let d = d.pop()?;
    assert!(d.path.ends_with(Path::new("10_New").join(format!("object.{}", newer().ext))), "{d:?}");
    Some((d.severity, d.message))
}

fn assert_found(got: Option<(Severity, String)>, severity: Severity, parts: &[&str]) {
    let (s, m) = got.expect("a message");
    assert_eq!(s, severity, "{m}");
    for p in parts {
        assert!(m.contains(p), "{p}: {m}");
    }
}

#[test]
fn releases_and_formats_belong_together() {
    let version = DOCDIR_IMAGE.rsplit(":v").next().unwrap();
    assert_eq!(release(DOCDIR_COMMIT), Some(version), "docdir-releases.txt lacks the supported DocDir");
    let list = include_str!("../src/docdir-releases.txt");
    for since in OBJECT_TYPES.iter().filter_map(|o| o.since) {
        assert!(list.lines().any(|l| l.starts_with(&format!("{since} "))), "{since} is no release");
    }
}

#[test]
fn flake_lock_decides_without_settings() {
    let old = collection("old", Some(OLD));
    assert_found(found(&old, nix()), Severity::Warning, &[newer().name, "braucht DocDir 1.2.0", "DocDir 1.1.0", "flake.lock"]);
    assert_eq!(found(&collection("new", Some(DOCDIR_COMMIT)), nix()), None);
    assert_eq!(found(&collection("nolock", None), nix()), None);
    assert_found(found(&collection("fork", Some(FORK)), nix()), Severity::Info, &["nicht bestimmen"]);
    // The image with Nix takes DocDir from the lock as well.
    for image in ["auto", "nixos/nix", "registry.local/visualdocdir/docdir-nix:abc"] {
        assert_found(found(&old, docker(image)), Severity::Warning, &["DocDir 1.1.0"]);
    }
}

#[test]
fn path_input_in_the_lock() {
    let base = collection("path", None);
    docdir_source(&base.join("vendor/docdir"), "plantuml svg");
    fs::write(base.join("flake.lock"), r#"{"nodes":{"docdir":{"locked":{"type":"path","path":"./vendor/docdir"}},"root":{"inputs":{"docdir":"docdir"}}},"root":"root"}"#).unwrap();
    assert_found(found(&base, nix()), Severity::Warning, &["zeichnet es nicht", "vendor/docdir"]);
}

#[test]
fn submodule_is_read_itself() {
    let base = collection("sub", Some(OLD));
    let on = DocdirSettings { use_doc_dir_submodule: true, ..nix() };
    // Without the folder the build ignores the setting.
    assert_found(found(&base, on.clone()), Severity::Warning, &["DocDir 1.1.0"]);
    docdir_source(&base.join("external/DocDir"), &format!("plantuml {}", newer().ext));
    assert_found(found(&base, on.clone()), Severity::Info, &["flake.lock steht DocDir 1.1.0", "external/DocDir", "bei anderen"]);
    fs::write(base.join("flake.lock"), lock(DOCDIR_COMMIT)).unwrap();
    assert_eq!(found(&base, on.clone()), None);
    docdir_source(&base.join("external/DocDir"), "plantuml svg");
    assert_found(found(&base, on), Severity::Warning, &["zeichnet es nicht", "external/DocDir"]);
    assert_eq!(found(&base, nix()), None, "submodule not used");
}

#[test]
fn docker_image_names_the_version() {
    let base = collection("image", Some(DOCDIR_COMMIT));
    assert_found(found(&base, docker("ghcr.io/sandroro/docdir:v1.1.0")), Severity::Warning, &["DocDir 1.1.0", "ghcr.io/sandroro/docdir:v1.1.0"]);
    assert_found(found(&base, docker(&format!("localhost:5000/docdir:sha-{OLD}"))), Severity::Warning, &["DocDir 1.1.0"]);
    assert_found(found(&base, docker("ghcr.io/sandroro/docdir:latest")), Severity::Info, &["nicht bestimmen"]);
    assert_found(found(&base, docker("localhost:5000/tools")), Severity::Info, &["nicht bestimmen"]);
    assert_eq!(found(&base, docker("ghcr.io/sandroro/docdir:v1.3.0")), None);
    // Builds with Nix do not use the image.
    assert_eq!(found(&base, DocdirSettings { backend: "nix".into(), ..docker("x/docdir:v1.1.0") }), None);
    let old = collection("image-old", Some(OLD));
    assert_found(found(&old, docker(DOCDIR_IMAGE)), Severity::Info, &["bei anderen und in der CI"]);
}

#[test]
fn extra_arguments_override_the_input() {
    let base = collection("extra", Some(OLD));
    let own = base.join("own DocDir");
    docdir_source(&own, &format!("plantuml {}", newer().ext));
    let local = format!("path:{}", own.display());
    assert_found(found(&base, with_override(nix(), &local)), Severity::Info, &["bei anderen"]);
    assert_found(found(&base, with_override(nix(), "github:sandroro/DocDir/v1.0.0")), Severity::Warning, &["DocDir 1.0.0"]);
    assert_found(found(&base, with_override(nix(), &format!("github:sandroro/DocDir/{DOCDIR_COMMIT}"))), Severity::Info, &["bei anderen"]);
    // The last override counts, and it wins over the submodule.
    let mut s = DocdirSettings { use_doc_dir_submodule: true, ..with_override(nix(), &local) };
    docdir_source(&base.join("external/DocDir"), "plantuml");
    assert_found(found(&base, s.clone()), Severity::Info, &["bei anderen"]);
    s.extra_args.extend(with_override(nix(), "github:sandroro/DocDir/v1.0.0").extra_args);
    assert_found(found(&base, s), Severity::Warning, &["DocDir 1.0.0"]);
    // In a container only the repository is there, under /work.
    fs::write(base.join("flake.lock"), lock(DOCDIR_COMMIT)).unwrap();
    assert_found(found(&base, with_override(docker("auto"), "path:/work/external/DocDir")), Severity::Warning, &["/work/external/DocDir"]);
    assert_found(found(&base, with_override(docker("auto"), "path:/opt/DocDir")), Severity::Info, &["nicht bestimmen"]);
}

#[test]
fn docdir_toml_builds_with_the_image() {
    let base = collection("toml", Some(DOCDIR_COMMIT));
    let s = with_override(docker("ghcr.io/sandroro/docdir:v1.1.0"), &format!("github:sandroro/DocDir/{DOCDIR_COMMIT}"));
    assert_eq!(found(&base, s.clone()), None);
    fs::write(base.join("docdir.toml"), "[documents.Spec] # x\nsrc = \"Spec\"\n").unwrap();
    assert_found(found(&base, s), Severity::Warning, &["DocDir 1.1.0"]);
}

#[test]
fn given_docdir_counts_alone() {
    let base = collection("given", Some(OLD));
    let given = |d: &str| DocdirSettings { docdir: d.into(), ..docker("x/docdir:v1.1.0") };
    assert_eq!(found(&base, given("1.2.0")), None);
    assert_found(found(&base, given("v1.0.0")), Severity::Warning, &["DocDir 1.0.0"]);
    docdir_source(&base.join("mine"), "plantuml");
    assert_found(found(&base, given("mine")), Severity::Warning, &["mine"]);
}

/// The real sources in the submodule are recognized.
#[test]
fn submodule_of_this_repository() {
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../external/DocDir");
    if !own.join("flake.nix").is_file() {
        assert!(std::env::var_os("CI").is_none(), "submodule external/DocDir not checked out");
        return;
    }
    let base = collection("real", Some(DOCDIR_COMMIT));
    let u = usage(&base.join("Spec"), "Spec", &DocdirSettings { docdir: own.display().to_string(), ..Default::default() });
    let d = u.used.unwrap();
    assert!(OBJECT_TYPES.iter().all(|o| d.draws(o) == Some(true)), "{d:?}");
}
