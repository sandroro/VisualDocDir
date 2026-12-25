# Sources and version of VisualDocDir, shared by the package modules
# (editor.nix, visualdocdir.nix, servers.nix, windows.nix, vsix.nix). The modules live in tools/nix/modules; the
# sources are the repository root, cut down to what the build needs, so that a change
# to doc/ does not rebuild the app.
{ lib, ... }:
let
  root = ../../..;
  fs = lib.fileset;
in
{
  options.visualdocdir = {
    extensionSrc = lib.mkOption {
      type = lib.types.path;
      readOnly = true;
      description = "Sources of the VS Code extension (vsix.nix), apart from src: changing them rebuilds no Rust.";
      # Only tracked files: node_modules, server/, media/ … of a build in the tree stay out.
      default = fs.toSource {
        inherit root;
        fileset = fs.intersection (fs.gitTracked root) (fs.unions (map (p: root + "/${p}") [
          "editors/vscode"
          "templates"
          "tools/firewall"
          "LICENSE"
          "THIRD_PARTY_LICENSES.txt"
        ]));
      };
    };
    src = lib.mkOption {
      type = lib.types.path;
      readOnly = true;
      description = "Repository sources needed to build VisualDocDir.";
      default = fs.toSource {
        inherit root;
        fileset = fs.unions (map (p: root + "/${p}") [
          "Cargo.toml"
          "Cargo.lock"
          "schemas"
          "templates"
          "editors/vim"
          "editors/web/src"
          "editors/web/docdir"
          "editors/web/package.json"
          "editors/web/package-lock.json"
          "editors/web/tsconfig.json"
          "LICENSE"
          "THIRD_PARTY_LICENSES.txt"
        ]
        # Crates without the agent guides (AGENT.md, CLAUDE.md): editing them
        # does not rebuild the app.
        ++ [ (fs.difference (root + "/crates") (fs.fileFilter (f: f.hasExt "md") (root + "/crates"))) ]);
      };
    };
    version = lib.mkOption {
      type = lib.types.str;
      readOnly = true;
      description = "Version of VisualDocDir (Cargo workspace).";
      default = (builtins.fromTOML (builtins.readFile (root + "/Cargo.toml"))).workspace.package.version;
    };
  };
}
