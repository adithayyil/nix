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
  gnugrep,
  mpv,
  ffmpeg-headless,
  ffsubsync,
  socat,
}:

let
  subscore = writers.writePython3Bin "watch-subscore" {
    libraries = [ python3Packages.numpy ];
    flakeIgnore = [ "E501" ];
  } (builtins.readFile ./subscore.py);
in
writeShellApplication {
  name = "watch";
  runtimeInputs = [
    coreutils
    curl
    jq
    fzf
    gawk
    gnugrep
    mpv
    ffmpeg-headless
    ffsubsync
    socat
    subscore
  ];
  text = builtins.readFile ./watch.sh;

  meta = {
    description = "Pick a film or episode from a Stremio addon and play it in mpv with synced English subtitles";
    license = lib.licenses.mit;
    platforms = lib.platforms.unix;
    mainProgram = "watch";
  };
}
