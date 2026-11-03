{
  inputs = {
         nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
           utils.url = "github:numtide/flake-utils";
  };
  outputs =
    { nixpkgs, utils, rust-overlay, ... }:
    utils.lib.eachDefaultSystem (
      system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs { inherit system overlays; };
      in
      {
        devShells.default = pkgs.mkShell {
          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [
            (pkgs.rust-bin.selectLatestNightlyWith ( toolchain:
              toolchain.default.override {
                extensions = [ "rust-src" "rust-analyzer" ];
                # targets = [ "wasm32-unknown-unknown" ];
              }
            ))
            (pkgs.python3.withPackages (ps: []))
            pkgs.at-spi2-core
            pkgs.imagemagick
            pkgs.gnome-screenshot
            pkgs.gtk4
            pkgs.graphene
            pkgs.libadwaita
            pkgs.glib
          ];
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [
            pkgs.gtk4
            pkgs.graphene
            pkgs.libadwaita
            pkgs.glib
          ];
        };
      }
    );
}
