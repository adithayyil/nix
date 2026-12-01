{
  lib,
  stdenvNoCC,
  fetchurl,
}:

# "S1-mini" by "Superwhisper": the licence adds a term requiring that exact
# name and capitalization wherever the model is used or integrated.
stdenvNoCC.mkDerivation (finalAttrs: {
  pname = "s1-mini";
  version = "0-unstable-2026-08-28";

  src = fetchurl {
    url = "https://huggingface.co/superwhisper/s1-mini-GGUF/resolve/34add00a48a2e5d24e5a4ee5405a99620a3a240c/s1-mini-q4_k_m.gguf";
    hash = "sha256-O0Hr4lAsvQPoEdXRawIvWrVR7aWNYll9FS+JU1ADxjQ=";
  };

  dontUnpack = true;
  dontConfigure = true;
  dontBuild = true;

  installPhase = ''
    runHook preInstall

    install -Dm644 $src $out/share/s1-mini/s1-mini-q4_k_m.gguf
    install -Dm644 ${./chat-template.jinja} $out/share/s1-mini/chat-template.jinja

    runHook postInstall
  '';

  meta = {
    description = ''"S1-mini" by "Superwhisper", a 0.6B speech-to-text transcript normalizer (Q4_K_M GGUF)'';
    homepage = "https://huggingface.co/superwhisper/s1-mini-GGUF";
    license = {
      shortName = "s1-mini";
      fullName = "Apache License 2.0 with S1-mini naming term";
      url = "https://huggingface.co/superwhisper/s1-mini-GGUF/blob/34add00a48a2e5d24e5a4ee5405a99620a3a240c/LICENSE";
      free = true;
      redistributable = true;
    };
    platforms = lib.platforms.all;
  };
})
