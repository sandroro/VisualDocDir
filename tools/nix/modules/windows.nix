# Standalone app for Windows (PLT-006, PLT-010) as folder and zip, cross compiled:
# the same layout as tools/app-package/package.sh, but unsigned
# (tools/release/sign-packages.ps1 signs the finished packages).
#
#   nix build .#visualdocdir-windows   result/VisualDocDir-<version>-windows-x64.zip
#
# dd:urn:uuid:ac30197f-123a-4525-a513-a2a6dff091ea?rel=implement
{ config, lib, ... }:
let
  inherit (config.visualdocdir) src version;
  name = "VisualDocDir-${version}-windows-x64";
in
{
  perSystem = { config, pkgs, system, ... }: lib.mkIf (system == "x86_64-linux") {
    packages.visualdocdir-windows = pkgs.runCommand "visualdocdir-windows-${version}" { nativeBuildInputs = [ pkgs.zip ]; } ''
      mkdir -p ${name}
      cd ${name}
      install -m755 ${config.packages.vdd-app-windows}/bin/vdd-app.exe VisualDocDir.exe
      install -m644 -t . ${config.packages.vdd-app-windows}/bin/WebView2Loader.dll
      install -m755 -t . ${config.packages.vdd-lsp-windows}/bin/vdd-lsp.exe
      install -Dm644 -t media ${config.packages.visualdocdir-editor}/*
      cp -r --no-preserve=mode ${src}/templates templates
      cp -r --no-preserve=mode ${src}/editors/vim vim
      install -m644 -t . ${../../firewall}/vdd-firewall.ps1 ${src}/LICENSE ${src}/THIRD_PARTY_LICENSES.txt
      # The CRLF of a Windows text file for Notepad users.
      sed 's/@version@/${version}/; s/$/\r/' ${../../app-package/LIESMICH.txt} > LIESMICH.txt
      cd ..
      mkdir $out
      # Zip knows no dates before 1980.
      find ${name} -exec touch -d @315619200 {} +
      find ${name} | sort | TZ=UTC zip -qX $out/${name}.zip -@
    '';
  };
}
