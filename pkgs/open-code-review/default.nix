{
  lib,
  stdenvNoCC,
  fetchurl,
  makeWrapper,
  git,
}:

stdenvNoCC.mkDerivation (finalAttrs: {
  pname = "open-code-review";
  version = "1.12.9";

  src = fetchurl {
    url = "https://registry.npmjs.org/@alibaba-group/ocr-linux-x64/-/ocr-linux-x64-${finalAttrs.version}.tgz";
    hash = "sha256-VyAbCII9wTa9/qVz2fyh8Bc9pfdO6Sl4hBFIE9+8Sbg=";
  };

  nativeBuildInputs = [ makeWrapper ];

  dontConfigure = true;
  dontBuild = true;

  installPhase = ''
    runHook preInstall

    install -Dm755 bin/opencodereview $out/libexec/open-code-review/opencodereview
    makeWrapper $out/libexec/open-code-review/opencodereview $out/bin/ocr \
      --prefix PATH : ${lib.makeBinPath [ git ]}

    runHook postInstall
  '';

  meta = {
    description = "Alibaba's AI code review CLI: deterministic pipeline + LLM agent with line-level comments";
    homepage = "https://github.com/alibaba/open-code-review";
    license = lib.licenses.asl20;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    platforms = [ "x86_64-linux" ];
    mainProgram = "ocr";
  };
})
