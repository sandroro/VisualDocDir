# Development shell: Rust toolchain and Node.js (direnv: .envrc in the
# repository root; without direnv: nix develop).
{
  perSystem = { pkgs, ... }: {
    devShells.default = pkgs.mkShell {
      # No rustfmt on purpose: the code base is not rustfmt-formatted
      # (AGENT.md), format-on-save would rewrite whole files.
      packages = with pkgs; [
        rustc
        cargo
        clippy
        rust-analyzer
        # Web editor and extension tests, license check, editor bundle.
        nodejs_22
      ];
      # Standard library sources for rust-analyzer (go to definition in std).
      RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";
    };
  };
}
