# Programs for the platforms of the VSIX and the Windows package, cross
# compiled from Linux: no Windows machine, no rustup, no MinGW installation.
#
#   packages.x86_64-linux.vdd-lsp-linux     vdd-lsp, static (musl; also runs on Alpine)
#   packages.x86_64-linux.vdd-lsp-windows   vdd-lsp.exe (MinGW-w64)
#   packages.x86_64-linux.vdd-app-windows   vdd-app.exe (Tauri, WebView2) and WebView2Loader.dll
#
# dd:urn:uuid:ac30197f-123a-4525-a513-a2a6dff091ea?rel=implement
{ config, lib, ... }:
let
  inherit (config.visualdocdir) src version;

  crate = rustPlatform: args: rustPlatform.buildRustPackage ({
    inherit version src;
    cargoLock.lockFile = "${src}/Cargo.lock";
    # Tests run in the CI on the platform itself.
    doCheck = false;
    # Same programs with and without the Nix sandbox (Docker): rustc writes
    # source paths into panic messages, and the build directory differs.
    # As cargo config, because RUSTFLAGS would replace the flags of nixpkgs
    # for the target (e.g. static linking).
    postConfigure = ''
      mkdir -p .cargo
      printf "\n[target.'cfg(all())']\nrustflags = [\"--remap-path-prefix=%s=/build\"]\n" "$NIX_BUILD_TOP" >> .cargo/config.toml
    '';
  } // args);
in
{
  perSystem = { pkgs, system, ... }: lib.mkIf (system == "x86_64-linux") {
    packages =
      let
        windows = pkgs.pkgsCross.mingw-msvcrt-x86_64.rustPlatform;
      in
      {
        vdd-lsp-linux = crate pkgs.pkgsStatic.rustPlatform {
          pname = "vdd-lsp-linux";
          cargoBuildFlags = [ "-p" "vdd-lsp" ];
        };
        vdd-lsp-windows = crate windows {
          pname = "vdd-lsp-windows";
          cargoBuildFlags = [ "-p" "vdd-lsp" "--features" "vdd-lsp/resources" ];
        };
        vdd-app-windows = crate windows {
          pname = "vdd-app-windows";
          cargoBuildFlags = [ "-p" "vdd-app" "--features" "vdd-app/tauri" ];
          # windows-gnu links the WebView2 loader dynamically; it belongs next to the exe.
          postInstall = ''
            find target -name WebView2Loader.dll -path '*x64*' -exec install -Dm644 -t $out/bin {} \;
            test -e $out/bin/WebView2Loader.dll
          '';
        };
      };
  };
}
