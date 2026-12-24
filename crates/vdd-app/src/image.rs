//! Docker image of DocDir builds (PRV-002, ENV-002), as
//! `editors/vscode/src/imagelib.ts` – change both together. Two kinds:
//!
//! - an image with Nix (`nixos/nix`, or one of `tools/offline/make-image.sh`):
//!   Nix gets DocDir and the tools from the network or the store volume;
//! - DocDir's own image (`ghcr.io/sandroro/docdir`): DocDir, nixpkgs and all
//!   tools are in the image, a build needs no network. Its entry point is
//!   `docdir`, and a store volume would hide its tools.
//!
//! dd:urn:uuid:3ab2b1a6-e2a7-421a-97b0-f5e2bdc8b848?rel=implement

use std::path::Path;

use vdd_core::{DOCDIR_COMMIT, DOCDIR_IMAGE};

use crate::docdir::{flake_imports, sq};

/// Setting: DocDir's image if it is on this machine and fits, else [`NIX`].
pub const AUTO: &str = "auto";
/// The image with Nix.
pub const NIX: &str = "nixos/nix";
/// Attribute of the documents; only with it `docdir.toml` can stand in for the flake.
pub const ATTRIBUTE: &str = "legacyPackages.x86_64-linux.doc.{alias}.{format}";

/// Whether `docdir.toml` has a table for the document.
pub fn toml_lists(toml: &str, alias: &str) -> bool {
    toml.lines().any(|l| {
        let l = l.split('#').next().unwrap_or("").trim();
        l == format!("[documents.{alias}]") || l == format!("[documents.\"{alias}\"]")
    })
}

/// Whether the collection builds with what is in the pinned DocDir image: it
/// locks the same DocDir, and its flake has no inputs beyond DocDir, nixpkgs
/// and imported data – or `docdir.toml` describes the document.
pub fn fits(lock: &str, flake: &str, by_toml: bool) -> bool {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(lock) else { return false };
    let nodes = &v["nodes"];
    let Some(inputs) = v["root"].as_str().and_then(|r| nodes[r]["inputs"].as_object()) else { return false };
    let rev = inputs.get("docdir").and_then(|d| d.as_str()).and_then(|d| nodes[d]["locked"]["rev"].as_str());
    let imports = flake_imports(flake);
    rev == Some(DOCDIR_COMMIT) && (by_toml || inputs.keys().all(|k| k == "docdir" || k == "nixpkgs" || imports.iter().any(|i| &i.input == k)))
}

/// Whether an image is DocDir's: by its entry point (`docker image inspect`),
/// for an image that is not on this machine by its name.
pub fn is_docdir(image: &str, entrypoint: Option<&str>) -> bool {
    if let Some(e) = entrypoint {
        return e.contains("docdir-entrypoint");
    }
    let last = image.rsplit('/').next().unwrap_or("");
    last.split([':', '@']).next() == Some("docdir")
}

/// Image of a build. `entrypoint` asks Docker for the entry point of a local
/// image (none: not on this machine).
pub fn choose(setting: &str, fits: bool, entrypoint: impl Fn(&str) -> Option<String>) -> (String, bool) {
    if setting.is_empty() || setting == AUTO {
        let docdir = fits && entrypoint(DOCDIR_IMAGE).is_some_and(|e| is_docdir(DOCDIR_IMAGE, Some(&e)));
        return (if docdir { DOCDIR_IMAGE } else { NIX }.to_string(), docdir);
    }
    (setting.to_string(), is_docdir(setting, entrypoint(setting).as_deref()))
}

/// Image of the import tools: they need Nix, `tar` and downloads, which
/// DocDir's image does not provide.
pub fn for_import(setting: &str) -> &str {
    if setting.is_empty() || setting == AUTO || is_docdir(setting, None) {
        NIX
    } else {
        setting
    }
}

/// Script lines for DocDir's image: where its DocDir and nixpkgs are.
pub const SETUP: &str = "DOCDIR_FLAKE=$(grep -o \"path:/nix/store/[^'\\\" ]*\" \"$(command -v docdir)\" | head -n 1)
NIXPKGS=path:$(readlink -f /share/docdir/nixpkgs)
[ -n \"$DOCDIR_FLAKE\" ] && [ -d /share/docdir/nixpkgs ] || { echo '[VisualDocDir] not a DocDir image'; exit 1; }
export DOCDIR_FLAKE NIXPKGS";

/// Arguments of `nix build` for a document of `docdir.toml`, as `docdir build`
/// evaluates it, with the outputs of tools/nix/modules/docs.nix.
pub fn toml_target(alias: &str, stage: &str) -> String {
    let expr = format!(
        "let docdir = (builtins.getFlake (builtins.getEnv \"DOCDIR_FLAKE\")).legacyPackages.${{builtins.currentSystem}}.docdir; config = builtins.fromTOML (builtins.readFile /work/docdir.toml); more = d: d // {{ outputs = (d.outputs or [ ]) ++ [ \"pdf\" \"html\" \"html-one\" \"list\" \"log-annotations\" ]; }}; in (docdir.fromConfig {{ root = /work; config = config // {{ documents = builtins.mapAttrs (_: more) config.documents; }}; }}).documents.\"{alias}\".\"{stage}\""
    );
    format!("--impure --expr {}", sq(&expr))
}

/// Overrides for a flake: DocDir and nixpkgs of the image.
pub fn flake_overrides(submodule: bool) -> String {
    let docdir = if submodule { "path:/work/external/DocDir" } else { "$DOCDIR_FLAKE" };
    format!(" --override-input docdir \"{docdir}\" --override-input docdir/nixpkgs \"$NIXPKGS\"")
}

/// Whether a build failed because something was not on this machine.
pub fn missing_offline(log: &str) -> bool {
    ["Could not resolve host", "unable to download", "Unable to find image", "No such image"].iter().any(|m| log.contains(m))
}

/// What to do then.
pub fn offline_hint(de: bool) -> String {
    if de {
        format!("[VisualDocDir] Im Offline-Modus fehlt etwas, das der Build braucht. Einmal mit Netz „docker pull {DOCDIR_IMAGE}“ ausführen (oder das Image mit „docker load“ laden) und in den Einstellungen als Docker-Image „auto“ wählen; siehe Handbuch, „Bauen“.\n")
    } else {
        format!("[VisualDocDir] Something the build needs is missing in the offline mode. Run \"docker pull {DOCDIR_IMAGE}\" once with network (or load the image with \"docker load\") and set the Docker image to \"auto\" in the settings; see the manual, \"Bauen\".\n")
    }
}

/// `docdir.toml` of the collection describes the document.
pub fn by_toml(root: &Path, alias: &str, attribute: &str) -> bool {
    attribute == ATTRIBUTE && std::fs::read_to_string(root.join("docdir.toml")).is_ok_and(|t| toml_lists(&t, alias))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: &str = "[\"docdir-entrypoint\"]";

    fn repo(file: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file)).unwrap()
    }

    #[test]
    fn auto_takes_the_docdir_image_if_it_is_there_and_fits() {
        let local = |_: &str| Some(ENTRY.to_string());
        assert_eq!(choose("auto", true, local), (DOCDIR_IMAGE.into(), true));
        assert_eq!(choose("", true, local), (DOCDIR_IMAGE.into(), true));
        assert_eq!(choose("auto", false, local), (NIX.into(), false));
        assert_eq!(choose("auto", true, |_| None), (NIX.into(), false));
    }

    #[test]
    fn a_chosen_image_is_used_and_recognized() {
        assert_eq!(choose("nixos/nix", true, |_| Some("null".into())), ("nixos/nix".into(), false));
        assert_eq!(choose("registry.local/tools:1", false, |_| Some(ENTRY.into())), ("registry.local/tools:1".into(), true));
        assert!(is_docdir("ghcr.io/sandroro/docdir@sha256:00", None));
        assert!(is_docdir("localhost:5000/docdir", None));
        assert!(!is_docdir("visualdocdir/docdir-nix:15770bd50c65", None));
        assert_eq!(for_import("auto"), NIX);
        assert_eq!(for_import(DOCDIR_IMAGE), NIX);
        assert_eq!(for_import("visualdocdir/docdir-nix:1"), "visualdocdir/docdir-nix:1");
    }

    /// New collections fit; this repository's flake has inputs of the app and
    /// builds from docdir.toml.
    #[test]
    fn collections_that_fit() {
        let coll = repo("crates/vdd-core/src/collection.flake.lock");
        assert!(fits(&coll, "", false));
        assert!(!fits(&coll.replace(DOCDIR_COMMIT, "0000"), "", true));
        let own = repo("flake.lock");
        assert!(!fits(&own, "", false) && fits(&own, "", true));
        assert!(toml_lists(&repo("docdir.toml"), "VDDMan") && !toml_lists(&repo("docdir.toml"), "VDDReq.pdf2"));
        assert!(!fits("no json", "", true));
        let import = coll.replace("\"docdir\": \"docdir\",", "\"docdir\": \"docdir\", \"jira-A\": \"jira-A\",");
        assert!(!fits(&import, "", false));
        assert!(fits(&import, "    jira-A = { url = \"path:./x\"; flake = false; }; # vdd:import local\n", false));
    }
}
