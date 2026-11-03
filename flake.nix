{
  description = "Colodron - libadwaita audio metadata editor";
  inputs = {
         nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
           utils.url = "github:numtide/flake-utils";
  };
  outputs =
    { nixpkgs, utils, rust-overlay, ... }:
    utils.lib.eachDefaultSystem (system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs { inherit system overlays; };
        devToolchain = pkgs.rust-bin.selectLatestNightlyWith (toolchain:
          toolchain.default.override { extensions = [ "rust-src" "rust-analyzer" ]; }
        );
        buildToolchain = pkgs.rust-bin.selectLatestNightlyWith (toolchain: toolchain.minimal);
        rustPlatform = pkgs.makeRustPlatform {
          cargo = buildToolchain;
          rustc = buildToolchain;
        };
      in
      {
        devShells.default = pkgs.mkShell {
          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [
            devToolchain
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
        packages.default = rustPlatform.buildRustPackage {
          pname = "colodron";
          version = "0.1.0";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;

          nativeBuildInputs = [
            pkgs.pkg-config
            pkgs.wrapGAppsHook4
          ];
          buildInputs = [
            pkgs.gtk4
            pkgs.graphene
            pkgs.libadwaita
            pkgs.glib
          ];

          meta = {
            mainProgram = "colodron";
            description = "Libadwaita audio metadata editor";
            platforms = pkgs.lib.platforms.linux;
          };

          postInstall = ''
            install -Dm644 data/eu.evvie.Colodron.desktop \
              $out/share/applications/eu.evvie.Colodron.desktop
            install -Dm644 data/icons/eu.evvie.Colodron.svg \
              $out/share/icons/hicolor/scalable/apps/eu.evvie.Colodron.svg
            install -Dm644 data/eu.evvie.Colodron.metainfo.xml \
              $out/share/metainfo/eu.evvie.Colodron.metainfo.xml
          '';
        };
      }
    );
}
