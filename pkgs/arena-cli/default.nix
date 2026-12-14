{
  lib,
  buildNpmPackage,
  fetchFromGitHub,
}:

buildNpmPackage (finalAttrs: {
  pname = "arena-cli";
  version = "0.12.0";

  src = fetchFromGitHub {
    owner = "aredotna";
    repo = "cli";
    tag = "v${finalAttrs.version}";
    hash = "sha256-BtrytGTgUis24Re+cWjWwc+Vjpyge2zQln5yAzvmztc=";
  };

  npmDepsHash = "sha256-/LWR3dLz2MiAv8r9zRi/0Sr1Js23JY+gM/tviI9MkXE=";

  # `prepare` runs husky, which needs a git checkout.
  npmFlags = [ "--ignore-scripts" ];

  meta = {
    description = "Are.na CLI";
    homepage = "https://github.com/aredotna/cli";
    license = lib.licenses.unfree;
    platforms = lib.platforms.unix;
    mainProgram = "arena";
  };
})
