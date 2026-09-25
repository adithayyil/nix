{ pkgs, ... }:

let
  spotify-adblock = pkgs.rustPlatform.buildRustPackage (finalAttrs: {
    pname = "spotify-adblock";
    version = "1.1.1";
    src = pkgs.fetchFromGitHub {
      owner = "abba23";
      repo = "spotify-adblock";
      tag = "v${finalAttrs.version}";
      hash = "sha256-R1xM/a+EzFd3I94EVCphbW+M114x6CtIeCOi9Fd9tpc=";
    };
    cargoHash = "sha256-gxGetdqaoJa/ZF1VnW6UXJyJfLBGZxZnyKpT/Qk/8Og=";
    postInstall = ''
      install -Dm444 config.toml $out/share/spotify-adblock/config.toml
    '';
  });
in
pkgs.symlinkJoin {
  name = "spotify";
  paths = [ pkgs.spotify ];
  nativeBuildInputs = [ pkgs.makeWrapper ];
  postBuild = ''
    wrapProgram $out/bin/spotify \
      --set LD_PRELOAD ${spotify-adblock}/lib/libspotifyadblock.so
  '';
  # spotify-adblock (panic=abort) needs config.toml; expose it so home can drop the fallback
  passthru.adblockConfig = "${spotify-adblock}/share/spotify-adblock/config.toml";
}
