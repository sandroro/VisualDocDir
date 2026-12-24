# VS Code extension as VSIX with the language servers for Windows and Linux
# (PLT-005, PLT-010) – the same content as in a release (there the Windows server is
# signed if a certificate is set):
#
#   nix build .#vsix        result/visualdocdir-<version>.vsix
#   tools/build.sh          the same into build/, also without local Nix (Docker)
#
# Packaged by scripts/package.mjs of the extension; npm packages come from
# package-lock.json (importNpmLock, no hash to maintain).
#
# dd:urn:uuid:ac30197f-123a-4525-a513-a2a6dff091ea?rel=implement
{ config, lib, ... }:
let
  inherit (config.visualdocdir) extensionSrc version;
in
{
  perSystem = { config, pkgs, system, ... }: lib.mkIf (system == "x86_64-linux") {
    packages.vsix = pkgs.buildNpmPackage {
      pname = "visualdocdir-vsix";
      inherit version;
      src = extensionSrc;
      sourceRoot = "source/editors/vscode";
      nodejs = pkgs.nodejs_22;
      npmDeps = pkgs.importNpmLock { npmRoot = "${extensionSrc}/editors/vscode"; };
      npmConfigHook = pkgs.importNpmLock.npmConfigHook;
      # ../web (below) lies outside sourceRoot, which alone is made writable.
      postUnpack = "chmod -R u+w source";
      # vsce runs `vscode:prepublish`, which builds the editor in ../web. The
      # bundle is already built (editor.nix): put it in place and give ../web
      # a build script without effect.
      buildPhase = ''
        runHook preBuild
        mkdir -p ../web media server
        echo '{ "private": true, "scripts": { "build": "true" } }' > ../web/package.json
        install -m644 -t media ${config.packages.visualdocdir-editor}/*
        install -m755 -t server ${config.packages.vdd-lsp-linux}/bin/vdd-lsp ${config.packages.vdd-lsp-windows}/bin/vdd-lsp.exe
        npm run package -- --out "$PWD/visualdocdir-${version}.vsix"
        runHook postBuild
      '';
      installPhase = ''
        runHook preInstall
        install -Dm644 -t $out visualdocdir-${version}.vsix
        runHook postInstall
      '';
      dontFixup = true;
    };
  };
}
