{
  lib,
  stdenvNoCC,
  fetchurl,
  makeWrapper,
  nodejs,
  openssh,
  xdg-utils,
}:

stdenvNoCC.mkDerivation (finalAttrs: {
  pname = "machine0";
  version = "1.0.164";

  # Prebundled ESM (no npm deps), so the tarball is the whole package.
  src = fetchurl {
    url = "https://registry.npmjs.org/@machine0/cli/-/cli-${finalAttrs.version}.tgz";
    hash = "sha256-7BLWBUZcV7l4KTwf0RvIn2+z7P1w5Q4KWAwsiA1jHdw=";
  };

  nativeBuildInputs = [ makeWrapper ];

  installPhase = ''
    runHook preInstall

    mkdir -p $out/libexec/machine0
    cp -r bin dist package.json $out/libexec/machine0/

    makeWrapper ${lib.getExe nodejs} $out/bin/machine0 \
      --add-flags $out/libexec/machine0/bin/entry.cjs \
      --prefix PATH : ${
        lib.makeBinPath [
          openssh
          xdg-utils
        ]
      }

    runHook postInstall
  '';

  meta = {
    description = "machine0 — persistent cloud NixOS VMs from the CLI";
    homepage = "https://machine0.io";
    license = lib.licenses.unfree;
    sourceProvenance = [ lib.sourceTypes.binaryBytecode ];
    platforms = lib.platforms.unix;
    mainProgram = "machine0";
  };
})
