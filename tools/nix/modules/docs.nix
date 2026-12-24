# The DocDir documents of this repository: requirements (VDDReq), manuals
# (VDDMan, VDDManApp, VDDManVim, sources of the READMEs) and the schema docs, as
# described by docdir.toml (documents, schemas, templates; DOC-006) – the
# same file .github/workflows/docs.yml builds with the action of DocDir.
# They build with DocDir's own nixpkgs (input docdir/nixpkgs), not with the
# nixpkgs of the app, so that they use the same pipeline as every collection.
#
#   legacyPackages.x86_64-linux.doc.<VDDReq|VDDMan*|VDDSchema*>.<stage>
#   packages.x86_64-linux.VDDReq-html … (short names)
#   packages.x86_64-linux.docs            all of them: nix build .#docs
{ inputs, ... }:
let
  system = "x86_64-linux";
  root = ../../..;
  pkgs = import inputs.docdir.inputs.nixpkgs {
    inherit system;
    overlays = [ inputs.docdir.overlay ];
  };
  config = builtins.fromTOML (builtins.readFile (root + "/docdir.toml"));

  # Further DocDir outputs used by VisualDocDir: element list and build
  # annotations as CSV/XLSX (PRV-002, CHK-002). VDDMan has its own PDF and HTML
  # here only, docdir.toml builds it as part of VDDHandbuch.
  withExtraOutputs = _: d: d // {
    outputs = pkgs.lib.unique (d.outputs ++ [ "pdf" "html" "html-one" "list" "log-annotations" ]);
  };

  doc = (pkgs.docdir.fromConfig {
    inherit root;
    config = config // { documents = builtins.mapAttrs withExtraOutputs config.documents; };
  }).documents;
in
{
  perSystem = { lib, pkgs, system, ... }: lib.mkIf (system == "x86_64-linux") {
    legacyPackages = { inherit doc; };

    packages = {
      # All documents in the outputs of docdir.toml: result/<document>/<output>/
      docs = pkgs.linkFarm "visualdocdir-docs" (lib.concatLists (lib.mapAttrsToList
        (name: d: map (stage: { name = "${name}/${stage}"; path = doc.${name}.${stage}; }) d.outputs)
        config.documents));
      VDDReq-html = doc.VDDReq.html;
      VDDReq-pdf = doc.VDDReq.pdf;
      # fragment.full.xml with DocDir revisions, read by vdd-lsp (REF-008)
      VDDReq-full = doc.VDDReq.full;
      VDDMan-html = doc.VDDMan.html;
      VDDMan-pdf = doc.VDDMan.pdf;
      # the manual with the schema documents as appendices (SCH-007)
      VDDHandbuch-pdf = doc.VDDHandbuch.pdf;
    };
  };
}
