# VisualDocDir for Linux (PLT-008): the standalone app with its own window
# (Tauri on WebKitGTK), editor bundle, templates, language server, `vdd` CLI,
# Vim/Neovim configurations and a desktop entry – as packages and as NixOS
# and Home Manager modules that install it.
#
#   packages.visualdocdir           Tauri window (WebKitGTK)
#   packages.visualdocdir-browser   Edge/Chromium in app mode (tauri = false)
#   modules.nixos.visualdocdir      environment.systemPackages
#   modules.homeManager.visualdocdir  home.packages
#
# Crates come from Cargo.lock: no hash to maintain.
#
# dd:urn:uuid:0b24c836-1b85-499d-b6bb-e4d6fa776c07?rel=implement
{ config, lib, withSystem, ... }:
let
  inherit (config.visualdocdir) src version;

  package =
    {
      lib,
      rustPlatform,
      pkg-config,
      wrapGAppsHook3,
      webkitgtk_4_1,
      glib-networking,
      makeDesktopItem,
      copyDesktopItems,
      editor,
      tauri ? true,
    }:
    rustPlatform.buildRustPackage {
      pname = "visualdocdir";
      inherit version src;

      cargoLock.lockFile = "${src}/Cargo.lock";
      cargoBuildFlags = [ "-p" "vdd-app" "-p" "vdd-lsp" "-p" "vdd-cli" ] ++ lib.optionals tauri [ "--features" "vdd-app/tauri" ];
      # Tests run in the CI (they need git repositories and the DocDir submodule).
      doCheck = false;

      nativeBuildInputs = [ copyDesktopItems ] ++ lib.optionals tauri [ pkg-config wrapGAppsHook3 ];
      buildInputs = lib.optionals tauri [ webkitgtk_4_1 glib-networking ];
      # Only the app gets the GTK environment, not vdd-lsp and vdd.
      dontWrapGApps = true;

      desktopItems = [
        (makeDesktopItem {
          name = "visualdocdir";
          desktopName = "VisualDocDir";
          genericName = "DocDir-Editor";
          comment = "Visueller Editor für DocDir-Dokumente";
          exec = "visualdocdir %f";
          icon = "visualdocdir";
          categories = [ "Office" "Development" ];
          mimeTypes = [ "inode/directory" ];
        })
      ];

      postInstall = ''
        mv $out/bin/vdd-app $out/bin/visualdocdir
        ln -s visualdocdir $out/bin/vdd-app
        share=$out/share/visualdocdir
        install -Dm644 -t $share/media ${editor}/editor.js ${editor}/source.js ${editor}/editor.css
        cp -r templates $share/templates
        cp -r editors/vim $share/vim
        install -Dm644 crates/vdd-app/icons/icon.png $out/share/icons/hicolor/256x256/apps/visualdocdir.png
        install -Dm644 -t $out/share/doc/visualdocdir LICENSE THIRD_PARTY_LICENSES.txt
      '';

      postFixup = lib.optionalString tauri ''
        # DMA-BUF rendering of WebKitGTK shows blank windows on some GPU drivers.
        wrapGApp $out/bin/visualdocdir --set-default WEBKIT_DISABLE_DMABUF_RENDERER 1
      '';

      passthru = { inherit editor; };

      meta = {
        description = "Visual editor for DocDir documents (standalone app, language server, CLI)";
        homepage = "https://github.com/sandroro/VisualDocDir";
        license = lib.licenses.gpl3Plus;
        mainProgram = "visualdocdir";
        platforms = lib.platforms.linux;
      };
    };

  # The package of this flake for the system of a NixOS/Home Manager configuration.
  packageFor = pkgs: withSystem pkgs.stdenv.hostPlatform.system ({ config, ... }: config.packages.visualdocdir);
in
{
  perSystem = { config, pkgs, ... }: {
    packages = lib.mkIf pkgs.stdenv.hostPlatform.isLinux rec {
      visualdocdir = pkgs.callPackage package { editor = config.packages.visualdocdir-editor; };
      visualdocdir-browser = visualdocdir.override { tauri = false; };
      default = visualdocdir;
    };
  };

  flake.modules.nixos.visualdocdir = { pkgs, ... }: {
    environment.systemPackages = [ (packageFor pkgs) ];
  };

  flake.modules.homeManager.visualdocdir = { pkgs, ... }: {
    home.packages = [ (packageFor pkgs) ];
  };
}
