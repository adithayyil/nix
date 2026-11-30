{
  lib,
  stdenv,
  fetchurl,
  flatpak,
  ostree,
  autoPatchelfHook,
  makeWrapper,
  wrapGAppsHook4,
  gtk4,
  webkitgtk_6_0,
  glib,
  glib-networking,
  gsettings-desktop-schemas,
  hicolor-icon-theme,
  libgcc,
  bubblewrap,
  mpv-unwrapped,
  ffmpeg,
}:

stdenv.mkDerivation (finalAttrs: {
  pname = "aiostreams-desktop";
  version = "0.28.0";

  src = fetchurl {
    url = "https://github.com/Viren070/AIOStreams/releases/download/desktop-v${finalAttrs.version}/aiostreams-desktop-linux-x64.flatpak";
    hash = "sha256-texWmQ3WOJx0C+yFhZzr0PHMQ+KJRkdqzatIYJVCG8o=";
  };

  nativeBuildInputs = [
    flatpak
    ostree
    autoPatchelfHook
    makeWrapper
    wrapGAppsHook4
  ];

  buildInputs = [
    gtk4
    webkitgtk_6_0
    glib
    glib-networking
    gsettings-desktop-schemas
    hicolor-icon-theme
    libgcc
  ];

  # Seek previews load FFmpeg by SONAME instead of linking to it.
  runtimeDependencies = [ (lib.getLib ffmpeg) ];

  dontUnpack = true;
  dontBuild = true;
  dontWrapGApps = true;

  installPhase = ''
    runHook preInstall

    ostree --repo=repo init --mode=bare-user-only
    ostree --repo=repo config set core.min-free-space-percent 0
    flatpak build-import-bundle repo "$src"
    ref=$(ostree --repo=repo refs)
    ostree --repo=repo checkout --user-mode "$ref" app

    mkdir -p "$out/libexec" "$out/share"
    cp -r app/files/lib/aiostreams-desktop "$out/libexec/"
    cp -r app/files/share/{applications,icons,metainfo,licenses} "$out/share/"

    runHook postInstall
  '';

  postFixup = ''
    makeWrapper "$out/libexec/aiostreams-desktop/aiostreams-desktop" "$out/bin/aiostreams-desktop" \
      "''${gappsWrapperArgs[@]}" \
      --prefix PATH : "${lib.makeBinPath [ bubblewrap ]}" \
      --set-default AIOSTREAMS_LIBMPV "${lib.getLib mpv-unwrapped}/lib/libmpv.so.2"
  '';

  meta = {
    description = "Official AIOStreams desktop player";
    homepage = "https://aiostreams.org/apps/desktop";
    license = lib.licenses.agpl3Only;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    platforms = [ "x86_64-linux" ];
    mainProgram = "aiostreams-desktop";
  };
})
