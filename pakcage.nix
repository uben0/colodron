{ lib, rustPlatform, pkg-config, wrapGAppsHook4, gtk4, graphene, libadwaita, glib }:
rustPlatform.buildRustPackage {
  pname = "colodron";
  version = "0.1.0";
  src = ./.;
  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = [
    pkg-config
    wrapGAppsHook4
  ];
  buildInputs = [
    gtk4
    graphene
    libadwaita
    glib
  ];

  meta = {
    mainProgram = "colodron";
    description = "Libadwaita audio metadata editor";
    platforms = lib.platforms.linux;
  };

  postInstall = ''
    install -Dm644 data/eu.evvie.Colodron.desktop \
      $out/share/applications/eu.evvie.Colodron.desktop
    install -Dm644 data/icons/eu.evvie.Colodron.svg \
      $out/share/icons/hicolor/scalable/apps/eu.evvie.Colodron.svg
    install -Dm644 data/eu.evvie.Colodron.metainfo.xml \
      $out/share/metainfo/eu.evvie.Colodron.metainfo.xml
  '';
}
