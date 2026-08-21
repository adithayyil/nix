{
  lib,
  stdenv,
  fetchurl,
  autoPatchelfHook,
  makeWrapper,
  wrapGAppsHook4,
  copyDesktopItems,
  makeDesktopItem,
  webkitgtk_6_0,
  gtk4,
  libsoup_3,
  glib,
  hicolor-icon-theme,
  gsettings-desktop-schemas,
  libgcc,
}:

stdenv.mkDerivation (finalAttrs: {
  pname = "space";
  version = "0.1.692";

  src = fetchurl {
    url = "https://downloads.spacefs.com/space/space-linux-${finalAttrs.version}-x86_64.tar.gz";
    hash = "sha256-4kpoKEvsz69wKwfknCQr16DVWH1Yhl8SH/b9HE4934k=";
  };

  sourceRoot = ".";

  nativeBuildInputs = [
    autoPatchelfHook
    makeWrapper
    wrapGAppsHook4
    copyDesktopItems
  ];

  buildInputs = [
    webkitgtk_6_0
    gtk4
    libsoup_3
    glib
    libgcc
    hicolor-icon-theme
    gsettings-desktop-schemas
  ];

  dontBuild = true;

  installPhase = ''
    runHook preInstall

    mkdir -p $out/libexec/space
    cp -r space-linux bin WebUI share $out/libexec/space/

    install -Dm644 $out/libexec/space/share/icons/so.getspace.Space.png \
      $out/share/icons/hicolor/512x512/apps/so.getspace.Space.png

    # CLI and daemon are statically linked; keep them accessible by the GUI
    # while also exposing them on $PATH for convenience.
    makeWrapper $out/libexec/space/bin/space $out/bin/space-cli
    makeWrapper $out/libexec/space/bin/spacefs-fused $out/bin/spacefs-fused

    runHook postInstall
  '';

  postFixup = ''
    # Wrap the GUI binary via a launcher so current_exe() still points to the
    # real space-linux inside $out/libexec/space, where WebUI/ and bin/ live.
    makeWrapper $out/libexec/space/space-linux $out/bin/space "''${gappsWrapperArgs[@]}"
  '';

  desktopItems = [
    (makeDesktopItem {
      name = "so.getspace.Space";
      exec = "space %u";
      icon = "so.getspace.Space";
      desktopName = "Space";
      genericName = "Cloud Drive";
      comment = "Infinite space on your computer";
      categories = [
        "Utility"
        "FileTools"
        "Network"
      ];
      mimeTypes = [ "x-scheme-handler/space" ];
      keywords = [
        "drive"
        "cloud"
        "storage"
        "files"
      ];
      startupNotify = false;
    })
  ];

  meta = with lib; {
    description = "Space — infinite cloud drive that mounts like local storage";
    homepage = "https://spacefs.com";
    license = licenses.unfree;
    sourceProvenance = with sourceTypes; [ binaryNativeCode ];
    platforms = [ "x86_64-linux" ];
    mainProgram = "space";
  };
})
