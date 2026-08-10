{
  config,
  pkgs,
  pkgs-stable,
  lib,
  inputs,
  ...
}:

let
  davinci = import ../pkgs/davinci-resolve { inherit pkgs pkgs-stable; };
  vesktop = import ../pkgs/vesktop { inherit pkgs; };
  photogimp = pkgs.callPackage ../pkgs/photogimp { };
  spicePkgs = inputs.spicetify-nix.legacyPackages.${pkgs.stdenv.hostPlatform.system};
in
{
  imports = [
    ./desktop/sway.nix
    ./programs/foot.nix
    ./programs/fuzzel.nix
    ./programs/tmux.nix
    ./programs/mako.nix
    ./programs/git.nix
    ./programs/ssh.nix
    ./programs/zed.nix
    ./programs/neovim.nix
    ./programs/zathura.nix
    ./programs/kanshi.nix
    ./shell/bash.nix
  ];

  programs.spicetify = {
    enable = true;
    enabledExtensions = with spicePkgs.extensions; [
      adblock
      hidePodcasts
    ];
    theme = spicePkgs.themes.comfy;
    colorScheme = "rose-pine-dawn";
  };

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

      # nix tools
      nixfmt
      nixfmt-tree
      deploy-rs

      # python tools
      uv

      # communication
      signal-desktop

      # media
      mpv
      nicotine-plus

      # creative
      art
      figma-linux
      obs-studio

      # gaming
      lumafly
      prismlauncher

      # utils
      localsend
      qbittorrent
      android-tools
      universal-android-debloater
      exiftool

      # wl utilities
      brightnessctl
      wl-clipboard
      hyprshot
      swaylock-effects
      waybar
      pulseaudio
      libnotify
    ])
    ++ [
      vesktop
      photogimp
      davinci
      (pkgs.writeShellScriptBin "ff-ext" (builtins.readFile ../scripts/ff-ext.sh))
      (pkgs.writeShellScriptBin "audio-cycle" (builtins.readFile ../scripts/audio_switcher.sh))
      (pkgs.writeShellScriptBin "xhci-reset" (builtins.readFile ../scripts/usb_reset.sh))
      (pkgs.writeShellScriptBin "rawcp" (builtins.readFile ../scripts/rawcp.sh))
      (pkgs.writeShellScriptBin "watch" (builtins.readFile ../scripts/watch.sh))
      (pkgs.writeShellScriptBin "pomo" (builtins.readFile ../scripts/pomo.sh))
    ];

  xdg.enable = true;

  home.sessionVariables = {
    ELECTRON_OZONE_PLATFORM_HINT = "auto";
    NIXOS_OZONE_WL = "1";
    EDITOR = "nvim";
  };
}
