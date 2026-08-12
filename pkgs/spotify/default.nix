{ pkgs, ... }:

let
  spotify-adblock = pkgs.rustPlatform.buildRustPackage rec {
    pname = "spotify-adblock";
    version = "1.1.0";
    src = pkgs.fetchFromGitHub {
      owner = "abba23";
      repo = "spotify-adblock";
      tag = "v${version}";
      hash = "sha256-Em8ICO+GtA1k/urBA7e9+OdZmHvthTy+iRWueUz4+40=";
    };
    cargoHash = "sha256-gxGetdqaoJa/ZF1VnW6UXJyJfLBGZxZnyKpT/Qk/8Og=";
    postInstall = ''
      install -Dm444 config.toml $out/share/spotify-adblock/config.toml
    '';
  };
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
