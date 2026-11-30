{
  pkgs,
  pkgs-stable,
  lib,
  ...
}:

let
  davinci = pkgs.callPackage ../pkgs/davinci-resolve { pkgsStable = pkgs-stable; };
  vesktop = pkgs.callPackage ../pkgs/vesktop { };
  photogimp = pkgs.callPackage ../pkgs/photogimp { };
  spotify = pkgs.callPackage ../pkgs/spotify { };
  space = pkgs.callPackage ../pkgs/space { };
  machine0 = pkgs.callPackage ../pkgs/machine0 { };
  open-code-review = pkgs.callPackage ../pkgs/open-code-review { };
  effectcraft = pkgs.callPackage ../pkgs/effectcraft { };
  aiostreams-desktop = pkgs.callPackage ../pkgs/aiostreams-desktop { };
in
{
  imports = [
    ./sops.nix
    ./desktop/sway.nix
    ./programs/foot.nix
    ./programs/fuzzel.nix
    ./programs/handy.nix
    ./programs/tmux.nix
    ./programs/mako.nix
    ./programs/git.nix
    ./programs/ssh.nix
    ./programs/neovim.nix
    ./programs/opencode.nix
    ./programs/pi.nix
    ./programs/zathura.nix
    ./programs/kanshi.nix
    ./shell/bash.nix
  ];

  # spotify-adblock needs config.toml; user config wins, this is the fallback
  xdg.configFile."spotify-adblock/config.toml".source = spotify.adblockConfig;

  home.username = "adi";
  home.homeDirectory = "/home/adi";

  programs.home-manager.enable = true;

  home.stateVersion = "25.05";

  home.packages =
    (with pkgs; [
      # dev
      rustc
      cargo
      rust-analyzer
      rustfmt
      gcc
      rustlings
      typst
      bruno
      nodejs

      # cli
      wget
      curl
      btop
      just
      jq
      fzf
      fd

      # AI
      claude-code
      github-copilot-cli
      devin-cli
      open-code-review

      # nix tools
      nixfmt
      nixfmt-tree

      # python tools
      uv

      # communication
      signal-desktop

      # media
      aiostreams-desktop
      mpv
      nicotine-plus

      # creative
      art
      figma-linux
      obs-studio
      effectcraft

      # gaming
      lumafly
      prismlauncher

      # utils
      chromium
      localsend
      qbittorrent
      android-tools
      universal-android-debloater
      exiftool

      # wl utilities
      brightnessctl
      wl-clipboard
      hyprshot
      pulseaudio
      libnotify

      vesktop
      photogimp
      spotify
      davinci
      space
      machine0
    ])
    ++ lib.mapAttrsToList (name: src: pkgs.writeShellScriptBin name (builtins.readFile src)) {
      "ff-ext" = ../scripts/ff-ext.sh;
      "audio-cycle" = ../scripts/audio_switcher.sh;
      "xhci-reset" = ../scripts/usb_reset.sh;
      "rawcp" = ../scripts/rawcp.sh;
      "pomo" = ../scripts/pomo.sh;
      "aod" = ../scripts/aod.sh;
      "sops-check" = ../scripts/sops-check.sh;
      "oc-switch" = ../scripts/oc-switch.sh;
    };

  xdg.enable = true;

  home.sessionVariables = {
    ELECTRON_OZONE_PLATFORM_HINT = "auto";
    NIXOS_OZONE_WL = "1";
    EDITOR = "nvim";
  };
}
