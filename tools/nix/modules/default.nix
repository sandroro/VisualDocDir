# `nix build` without a name builds everything VisualDocDir ships (PLT-010),
# with the names of the release files:
#
#   result/visualdocdir-<version>.vsix                 VS Code extension
#   result/store/visualdocdir-<version>-<target>.vsix  one per platform for the stores
#   result/VisualDocDir-<version>-windows-x64.zip      standalone app for Windows
#   result/vdd-lsp-<version>-{windows-x64.exe,linux-x64}
#   result/linux/                                      standalone app for Linux (PLT-008)
#
# The Windows programs are unsigned: a build must not depend on a secret.
# tools/release/sign-packages.ps1 signs the finished packages afterwards.
# The documents are a build of their own (docs.nix): nix build .#docs
# Systems without cross builds get the Linux app alone. `nix run .` starts
# the app.
#
# dd:urn:uuid:ac30197f-123a-4525-a513-a2a6dff091ea?rel=implement
{ config, lib, ... }:
let
  inherit (config.visualdocdir) version;
in
{
  perSystem = { config, pkgs, system, ... }: lib.mkIf pkgs.stdenv.hostPlatform.isLinux {
    packages.default =
      if system != "x86_64-linux" then config.packages.visualdocdir
      else pkgs.runCommand "visualdocdir-all-${version}" { } ''
        mkdir $out
        ln -s -t $out ${config.packages.vsix}/*.vsix ${config.packages.visualdocdir-windows}/*.zip
        ln -s ${config.packages.vsix-store} $out/store
        ln -s ${config.packages.vdd-lsp-windows}/bin/vdd-lsp.exe $out/vdd-lsp-${version}-windows-x64.exe
        ln -s ${config.packages.vdd-lsp-linux}/bin/vdd-lsp $out/vdd-lsp-${version}-linux-x64
        ln -s ${config.packages.visualdocdir} $out/linux
      '';

    apps.default = {
      type = "app";
      program = lib.getExe config.packages.visualdocdir;
      meta.description = "Visual editor for DocDir documents (standalone app)";
    };
  };
}
