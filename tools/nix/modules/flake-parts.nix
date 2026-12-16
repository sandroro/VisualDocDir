# flake-parts itself: the systems and `flake.modules`, through which the
# features export their NixOS and Home Manager modules.
{ inputs, ... }:
{
  imports = [ inputs.flake-parts.flakeModules.modules ];

  # The app is Linux only (see visualdocdir.nix), the documents only build on
  # x86_64-linux (docs.nix); the dev shell also runs on macOS.
  systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
}
