# Editor bundle (editor.js, source.js, editor.css) of editors/web, shipped with the app.
# The build script of editors/web writes it to ../vscode/media; npm packages
# come from package-lock.json (importNpmLock, no hash to maintain).
{ config, ... }:
let
  inherit (config.visualdocdir) src version;
in
{
  perSystem = { pkgs, ... }: {
    packages.visualdocdir-editor = pkgs.buildNpmPackage {
      pname = "visualdocdir-editor";
      inherit version;
      src = "${src}/editors/web";
      nodejs = pkgs.nodejs_22;
      npmDeps = pkgs.importNpmLock { npmRoot = "${src}/editors/web"; };
      npmConfigHook = pkgs.importNpmLock.npmConfigHook;
      preBuild = "mkdir -p ../vscode/media";
      installPhase = ''
        runHook preInstall
        install -Dm644 -t $out ../vscode/media/editor.js ../vscode/media/source.js ../vscode/media/editor.css
        runHook postInstall
      '';
    };
  };
}
