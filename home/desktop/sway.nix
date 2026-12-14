{
  config,
  lib,
  pkgs,
  ...
}:

let
  mod = "Mod4";
  terminal = "foot";
  menu = "fuzzel";

  p = import ../palette.nix;
  colors = {
    base = "#${p.base}";
    text = "#${p.text}";
    accent = "#${p.iris}";
    muted = "#${p.muted}";
    rose = "#${p.rose}";
    gold = "#${p.gold}";
  };
in
{
  imports = [
    ./waybar.nix
    ../programs/swaylock.nix
    ../programs/swayidle.nix
  ];

  wayland.windowManager.sway = {
    enable = true;
    systemd.variables = lib.mkOptionDefault [ "SSH_AUTH_SOCK" ];
    config = {
      modifier = mod;
      inherit terminal menu;

      bars = [ ];

      output = {
        "*" = {
          bg = "${colors.base} solid_color";
        };
      };

      input = {
        "type:touchpad" = {
          natural_scroll = "enabled";
        };
        "type:keyboard" = {
          repeat_delay = "200";
          repeat_rate = "40";
        };
      };

      window = {
        border = 2;
        titlebar = false;
      };

      floating = {
        border = 2;
        titlebar = false;
      };

      gaps = {
        inner = 10;
        outer = 5;
      };

      colors = {
        focused = {
          border = colors.accent;
          background = colors.base;
          text = colors.text;
          indicator = colors.accent;
          childBorder = colors.accent;
        };
        focusedInactive = {
          border = colors.muted;
          background = colors.base;
          text = colors.text;
          indicator = colors.muted;
          childBorder = colors.muted;
        };
        unfocused = {
          border = colors.muted;
          background = colors.base;
          text = colors.text;
          indicator = colors.muted;
          childBorder = colors.muted;
        };
        urgent = {
          border = colors.gold;
          background = colors.base;
          text = colors.gold;
          indicator = colors.muted;
          childBorder = colors.gold;
        };
      };

      keybindings = {
        "${mod}+Return" = "exec ${terminal}";
        "${mod}+w" = "kill";
        "${mod}+space" = "exec ${menu}";
        "${mod}+e" = "exec thunar";
        "${mod}+Shift+r" = "reload";
        "${mod}+Shift+e" = "exec swaymsg exit";
        "${mod}+Escape" = "exec ${pkgs.swaylock-effects}/bin/swaylock -f";
        "${mod}+p" = "exec ${terminal} -e ${lib.getExe config.programs.herdr.package}";

        "${mod}+h" = "focus left";
        "${mod}+j" = "focus down";
        "${mod}+k" = "focus up";
        "${mod}+l" = "focus right";

        "${mod}+Shift+h" = "move left";
        "${mod}+Shift+j" = "move down";
        "${mod}+Shift+k" = "move up";
        "${mod}+Shift+l" = "move right";

        "${mod}+Shift+Left" = "move workspace to output left";
        "${mod}+Shift+Right" = "move workspace to output right";
        "${mod}+Shift+Up" = "move workspace to output up";
        "${mod}+Shift+Down" = "move workspace to output down";

        "${mod}+1" = "workspace number 1";
        "${mod}+2" = "workspace number 2";
        "${mod}+3" = "workspace number 3";
        "${mod}+4" = "workspace number 4";
        "${mod}+5" = "workspace number 5";
        "${mod}+6" = "workspace number 6";
        "${mod}+7" = "workspace number 7";
        "${mod}+8" = "workspace number 8";
        "${mod}+9" = "workspace number 9";
        "${mod}+0" = "workspace number 10";

        "${mod}+Shift+1" = "move container to workspace number 1";
        "${mod}+Shift+2" = "move container to workspace number 2";
        "${mod}+Shift+3" = "move container to workspace number 3";
        "${mod}+Shift+4" = "move container to workspace number 4";
        "${mod}+Shift+5" = "move container to workspace number 5";
        "${mod}+Shift+6" = "move container to workspace number 6";
        "${mod}+Shift+7" = "move container to workspace number 7";
        "${mod}+Shift+8" = "move container to workspace number 8";
        "${mod}+Shift+9" = "move container to workspace number 9";
        "${mod}+Shift+0" = "move container to workspace number 10";

        "${mod}+f" = "fullscreen";
        "${mod}+Shift+space" = "floating toggle";

        "XF86AudioMute" = "exec wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle";
        "XF86AudioLowerVolume" = "exec wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-";
        "XF86AudioRaiseVolume" = "exec wpctl set-volume -l 1.5 @DEFAULT_AUDIO_SINK@ 5%+";
        "XF86MonBrightnessDown" = "exec brightnessctl set 5%-";
        "XF86MonBrightnessUp" = "exec brightnessctl set 5%+";

        "${mod}+s" = "exec hyprshot -m region -o /tmp/ss";
        "${mod}+Shift+s" = "exec hyprshot -m region --clipboard-only";

        "${mod}+Shift+a" = "exec ${config.home.homeDirectory}/.config/sway/audio_switcher.sh";

        # Fallback toggle (USR1 = with cleanup) if Handy's evdev backend fails to init.
        "${mod}+Shift+period" = "exec pkill -USR1 -f '^handy'";
      };

      startup = [
        { command = "mako"; }
        { command = "waybar"; }
        { command = "handy --start-hidden"; }
      ];
    };

    extraConfig = ''
      include /etc/sway/config.d/*
    '';
  };

  home.file.".config/sway/audio_switcher.sh" = {
    source = ../../scripts/audio_switcher.sh;
    executable = true;
  };
}
