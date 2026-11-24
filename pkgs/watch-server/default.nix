{
  lib,
  rustPlatform,
}:

rustPlatform.buildRustPackage (finalAttrs: {
  pname = "watch-server";
  version = "0.1.0";
  src = ../../vendor/watch-server;

  cargoHash = "sha256-qP91Muco4Iw4xfidf7IrqO2nbt7l4sR9pg1VWkm0D2Y=";

  meta = {
    description = "Headless watch media server";
    mainProgram = finalAttrs.pname;
    platforms = lib.platforms.linux;
  };
})
