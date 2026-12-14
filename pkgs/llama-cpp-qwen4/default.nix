{
  lib,
  stdenvNoCC,
  fetchurl,
  autoPatchelfHook,
  stdenv,
  openssl,
}:

# The workstation's Nixpkgs llama.cpp pin predates Qwen4 support.
stdenvNoCC.mkDerivation (finalAttrs: {
  pname = "llama-cpp-qwen4";
  version = "b12977";

  src = fetchurl {
    url = "https://github.com/ggml-org/llama.cpp/releases/download/${finalAttrs.version}/llama-${finalAttrs.version}-bin-ubuntu-x64.tar.gz";
    hash = "sha256-WQh+mvLmMKU7xBlJwpe2mjTYwrWqa2Dhqh/hGATQp2s=";
  };

  nativeBuildInputs = [ autoPatchelfHook ];
  buildInputs = [
    stdenv.cc.cc.lib
    openssl
  ];
  dontBuild = true;

  installPhase = ''
    runHook preInstall
    # Keep backends alongside the executable for llama.cpp's dynamic CPU dispatch.
    install -Dm755 llama-server "$out/bin/llama-server"
    cp -a lib*.so* "$out/bin/"
    install -Dm644 LICENSE "$out/share/licenses/llama-cpp/LICENSE"
    runHook postInstall
  '';

  meta = {
    description = "llama.cpp server with Qwen4 support";
    homepage = "https://github.com/ggml-org/llama.cpp";
    license = lib.licenses.mit;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    platforms = [ "x86_64-linux" ];
    mainProgram = "llama-server";
  };
})
