{ pkgs, ... }:

let
  watch = pkgs.writeShellScriptBin "watch" ''
    export COMET_URL="''${COMET_URL:-http://127.0.0.1:8000}"
    # audio routing: snapcast (Mac over LAN) by default, hdmi to fall back
    export MPV_HOME="/etc/mpv-''${WATCH_AUDIO:-snapcast}"
    exec ${../../scripts/watch/watch.sh} "$@"
  '';

  hdmiConf = ''
    vo=drm
    drm-connector=HDMI-A-1
    ao=alsa
    audio-device=alsa/plughw:CARD=PCH,DEV=3
  '';

  # laptop's internal speakers (ALC269 Analog = card 0 / device 0)
  speakerConf = ''
    vo=drm
    drm-connector=HDMI-A-1
    ao=alsa
    audio-device=alsa/plughw:CARD=PCH,DEV=0
  '';

  # raw PCM (no wav header) into the snapserver fifo; video still DRM on HDMI-A-1
  snapcastConf = ''
    vo=drm
    drm-connector=HDMI-A-1
    ao=pcm
    ao-pcm-file=/run/snapserver/mpv
    ao-pcm-waveheader=no
    audio-samplerate=48000
    audio-format=s16
    audio-channels=stereo
    audio-delay=-0.3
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
  users.users.adi.extraGroups = [
    "video"
    "audio"
  ];

  environment.etc."mpv-hdmi/mpv.conf".text = hdmiConf;
  environment.etc."mpv-snapcast/mpv.conf".text = snapcastConf;
  environment.etc."mpv-speaker/mpv.conf".text = speakerConf;

  # mpv --ao=pcm feeds a fifo that snapserver reads back out over the LAN
  services.snapserver = {
    enable = true;
    settings = {
      stream.source = "pipe:///run/snapserver/mpv?name=mpv&codec=pcm&sampleformat=48000:16:2";
      "tcp-streaming" = {
        enabled = true;
        codec = "pcm";
        sampleformat = "48000:16:2";
        buffer = 200;
      };
      "tcp-control".enabled = true;
      http = {
        enabled = true;
        doc_root = "${pkgs.snapcast}/share/snapserver/snapweb";
      };
    };
  };
}
