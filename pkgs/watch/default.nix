{
  lib,
  writeShellApplication,
  writers,
  python3Packages,
  coreutils,
  curl,
  jq,
  fzf,
  gawk,
  mpv,
  ffmpeg-headless,
  ffsubsync,
  socat,
}:

let
  subsync = writers.writePython3Bin "watch-subsync" {
    libraries = [ python3Packages.numpy ];
    flakeIgnore = [ "E501" ];
  } (builtins.readFile ./subsync.py);
in
writeShellApplication {
  name = "watch";
  runtimeInputs = [
    coreutils
    curl
    jq
    fzf
    gawk
    mpv
    ffmpeg-headless
    ffsubsync
    socat
    subsync
  ];
  runtimeEnv.WATCH_PROGRESS_LUA = "${./progress.lua}";
  text = builtins.readFile ./watch.sh;

  meta = {
    description = "watch it! anything!";
    license = lib.licenses.mit;
    platforms = lib.platforms.unix;
    mainProgram = "watch";
  };
}
