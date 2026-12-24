# VS Code extension as VSIX (PLT-005, PLT-010), unsigned; tools/release/
# sign-packages.ps1 signs the Windows server in the finished packages.
#
#   nix build .#vsix        result/visualdocdir-<version>.vsix, servers for Windows and Linux
#   nix build .#vsix-store  one VSIX per platform for VS Code Marketplace and Open VSX
#
# Packaged by scripts/package.mjs of the extension; npm packages come from
# package-lock.json (importNpmLock, no hash to maintain).
#
# dd:urn:uuid:ac30197f-123a-4525-a513-a2a6dff091ea?rel=implement
{ config, lib, ... }:
let
  inherit (config.visualdocdir) extensionSrc version;
  # Scheme of the stores: an odd minor version is a pre-release (AGENT.md).
  preRelease = lib.mod (lib.toInt (builtins.elemAt (lib.splitVersion version) 1)) 2 == 1;
in
{
  perSystem = { config, pkgs, system, ... }: lib.mkIf (system == "x86_64-linux") {
    packages =
      let
        windows = "${config.packages.vdd-lsp-windows}/bin/vdd-lsp.exe";
        linux = "${config.packages.vdd-lsp-linux}/bin/vdd-lsp";

        # packages: list of { file, servers, args } – arguments of package.mjs.
        extension = pname: packages: pkgs.buildNpmPackage {
          inherit pname version;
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
            mkdir -p ../web media
            echo '{ "private": true, "scripts": { "build": "true" } }' > ../web/package.json
            install -m644 -t media ${config.packages.visualdocdir-editor}/*
            ${lib.concatMapStrings (p: ''
              mkdir server
              install -m755 -t server ${toString p.servers}
              npm run package -- ${toString p.args} --out "$NIX_BUILD_TOP/${p.file}"
              rm -r server
            '') packages}
            runHook postBuild
          '';
          installPhase = ''
            runHook preInstall
            install -Dm644 -t $out "$NIX_BUILD_TOP"/*.vsix
            runHook postInstall
          '';
          dontFixup = true;
        };

        store = target: server: {
          file = "visualdocdir-${version}-${target}.vsix";
          servers = [ server ];
          args = [ "--store" "--target" target ] ++ lib.optional preRelease "--pre-release";
        };
      in
      {
        vsix = extension "visualdocdir-vsix" [
          { file = "visualdocdir-${version}.vsix"; servers = [ windows linux ]; args = [ ]; }
        ];
        # Exactly one language server each; the static musl server also runs on Alpine.
        vsix-store = extension "visualdocdir-vsix-store" [
          (store "win32-x64" windows)
          (store "linux-x64" linux)
          (store "alpine-x64" linux)
        ];
      };
  };
}
