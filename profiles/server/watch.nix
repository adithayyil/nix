{ pkgs, ... }:

let
  watch = pkgs.writeShellScriptBin "watch" ''
    export COMET_URL="''${COMET_URL:-http://127.0.0.1:8000}"
    exec ${../../scripts/watch/watch.sh} "$@"
  '';
in
{
  environment.systemPackages = with pkgs; [
    mpv
    fzf
    jq
    watch
  ];

  # access to /dev/dri (projector KMS) and /dev/snd (HDMI audio)
  users.users.adi.extraGroups = [ "video" "audio" ];

  # play straight to the projector over KMS/DRM; audio down the HDMI PCM
  environment.etc."mpv/mpv.conf".text = ''
    vo=drm
    drm-connector=HDMI-A-1
    ao=alsa
    audio-device=alsa/plughw:CARD=PCH,DEV=3
  '';
}
