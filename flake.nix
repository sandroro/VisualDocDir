{
  # VisualDocDir with Nix – one flake for the documentation (DocDir), the
  # standalone app for Linux (PLT-008) and the development shell.
  # flake-parts in the dendritic pattern: every file under tools/nix/modules
  # is a flake-parts module for one feature, imported by import-tree (paths
  # containing `/_` are skipped).
  #
  #   nix build                         everything VisualDocDir ships (PLT-010): VSIX,
  #                                     standalone apps for Windows and Linux, servers
  #   nix build .#vsix                  one of them: vsix, visualdocdir-windows,
  #                                     visualdocdir (Linux) …
  #   nix build .#docs                  all documents as PDF and HTML
  #   nix run . -- <folder>             start the app
  #   nix build .#VDDReq-html           requirements specification with DocDir
  #   direnv allow                      dev shell (.envrc); without direnv: nix develop
  #
  # Windows: the same commands in the repository root run Nix in Docker
  # (nix.cmd; PowerShell: .\nix build).
  #
  # As a flake input elsewhere: github:<owner>/VisualDocDir –
  # packages.<system>.visualdocdir, modules.nixos.visualdocdir,
  # modules.homeManager.visualdocdir.
  #
  # Two nixpkgs on purpose: the documents build with DocDir's own nixpkgs
  # (docdir/nixpkgs, the same as in every collection), the app and the dev
  # shell with a current one (DocDir's Rust is older than the workspace's
  # rust-version). New collections do not get this lock but
  # crates/vdd-core/src/collection.flake.lock (DocDir and its nixpkgs only);
  # a test keeps both in step.
  description = "VisualDocDir – documentation (DocDir), standalone app for Linux and development shell";

  inputs = {
    # Pinned to the same commit as the submodule external/DocDir.
    # Air-gapped: nix build --override-input docdir git+file:///path/to/DocDir
    docdir.url = "github:sandroro/DocDir/15770bd50c6582e5e28bd1d0a35ad0d393e83622";
    nixpkgs.url = "github:nixos/nixpkgs?ref=nixos-26.11";
    flake-parts = {
      url = "github:hercules-ci/flake-parts";
      inputs.nixpkgs-lib.follows = "nixpkgs";
    };
    import-tree.url = "github:denful/import-tree";
  };

  outputs = inputs: inputs.flake-parts.lib.mkFlake { inherit inputs; } (inputs.import-tree ./tools/nix/modules);
}
