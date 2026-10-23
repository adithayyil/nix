{
  lib,
  rustPlatform,
  pkg-config,
  alsa-lib,
  dbus,
  libGL,
  libxkbcommon,
  libx11,
  libxcursor,
  libxi,
  libxrandr,
  vulkan-loader,
  wayland,
}:

rustPlatform.buildRustPackage (finalAttrs: {
  pname = "effectcraft";
  # Local checkout (gaussian-splat plug-in + file parameters); .git is kept out of
  # the store because the workspace's rustfmt snapshot of it is 28M and target/ is 35G.
  version = "0.12.0+gaussian-splat";
  src = ../../vendor/effectcraft;

  # The workspace also holds the wasm web app; build the desktop app and the
  # headless CLI only.
  cargoBuildFlags = [
    "--package"
    "effectcraft"
    "--package"
    "effectcraft-cli"
  ];

  cargoHash = "sha256-SnWi5jM6sLTxK2xGqMJW40ljH8HPrj9mWRH24eB2rFI=";

  # Snapshot, oracle and round-trip suites want fixtures and ffmpeg builds that
  # the build sandbox doesn't have.
  doCheck = false;

  nativeBuildInputs = [ pkg-config ];

  # cpal links ALSA; winit, xkbcommon, rfd and wgpu dlopen their windowing, portal
  # and GPU backends at runtime, so they only need to be in the closure.
  buildInputs = [
    alsa-lib
    dbus
    libGL
    libxkbcommon
    libx11
    libxcursor
    libxi
    libxrandr
    vulkan-loader
    wayland
  ];

  # Nothing links against those dlopened libraries, so the stdenv rpath carries
  # ALSA alone and the window fails with "the wayland library could not be
  # loaded". Without libdbus the file dialogs can't reach the portal either.
  postFixup = ''
    patchelf --add-rpath ${
      lib.makeLibraryPath [
        (lib.getLib dbus)
        libGL
        libxkbcommon
        libx11
        libxcursor
        libxi
        libxrandr
        vulkan-loader
        wayland
      ]
    } $out/bin/effectcraft $out/bin/effectcraft-cli
  '';

  postInstall = ''
    install -Dm644 packaging/linux/ai.storyteller.effectcraft.desktop \
      $out/share/applications/ai.storyteller.effectcraft.desktop
    install -Dm644 packaging/linux/ai.storyteller.effectcraft.mime.xml \
      $out/share/mime/packages/ai.storyteller.effectcraft.xml

    substituteInPlace packaging/linux/ai.storyteller.effectcraft.metainfo.xml.in \
      --replace-fail "@VERSION@" ${finalAttrs.version} \
      --replace-fail "@DATE@" 2026-10-18
    install -Dm644 packaging/linux/ai.storyteller.effectcraft.metainfo.xml.in \
      $out/share/metainfo/ai.storyteller.effectcraft.metainfo.xml

    cp -R assets/app-icon/hicolor $out/share/icons/
  '';

  meta = {
    description = "Motion graphics and visual effects compositor";
    homepage = "https://getartcraft.com/apps/effectcraft";
    license = with lib.licenses; [
      mit
      asl20
    ];
    mainProgram = "effectcraft";
    platforms = lib.platforms.linux;
  };
})
