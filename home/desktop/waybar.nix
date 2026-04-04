{
  config,
  pkgs,
  lib,
  ...
}:

{
  programs.waybar = {
    enable = true;

    settings = {
      mainBar = {
        layer = "top";
        position = "top";
        height = 32;
        spacing = 4;

        modules-left = [
          "custom/nixos"
          "sway/workspaces"
          "sway/mode"
        ];
        modules-center = [ "clock" ];
        modules-right = [
          "tray"
          "network"
          "pulseaudio"
          "battery"
        ];

        "sway/workspaces" = {
          disable-scroll = true;
          all-outputs = true;
          format = "{icon}";
          format-icons = {
            focused = "●";
            default = "○";
          };
        };

        "sway/mode" = {
          format = "<span style=\"italic\"> {}</span>";
        };

        "custom/nixos" = {
          format = "󱄅";
          tooltip = false;
        };

        clock = {
          format = "{:%a %d %b  %H:%M}";
          tooltip-format = "<tt><small>{calendar}</small></tt>";
          calendar = {
            mode = "year";
            mode-mon-col = 3;
            weeks-pos = "right";
            on-scroll = 1;
            format = {
              months = "<span color='#9893a5'><b>{}</b></span>";
              days = "<span color='#9893a5'><b>{}</b></span>";
              weeks = "<span color='#797593'><b>W{}</b></span>";
              weekdays = "<span color='#d7827e'><b>{}</b></span>";
              today = "<span color='#907aa9'><b><u>{}</u></b></span>";
            };
          };
          interval = 60;
        };

        tray = {
          icon-size = 15;
          spacing = 8;
        };

        battery = {
          format = "{icon} {capacity}%";
          format-charging = "{icon} {capacity}%";
          format-plugged = "󰚥 {capacity}%";
          format-icons = {
            default = [
              "󰂎"
              "󰁺"
              "󰁻"
              "󰁼"
              "󰁽"
              "󰁾"
              "󰁿"
              "󰂀"
              "󰂁"
              "󰂂"
              "󰁹"
            ];
            charging = [
              "󰢜"
              "󰂆"
              "󰂇"
              "󰂈"
              "󰢝"
              "󰂉"
              "󰢞"
              "󰂊"
              "󰂋"
              "󰂅"
            ];
          };
          states = {
            warning = 30;
            critical = 15;
          };
          interval = 1;
          tooltip-format = "{timeTo}\n{power}W";
        };

        network = {
          interface = "wlp3s0";
          format-wifi = "{icon}";
          format-ethernet = "󰈀";
          format-disconnected = "󰖪";
          format-icons = [
            "󰤯"
            "󰤟"
            "󰤢"
            "󰤥"
            "󰤨"
          ];
          tooltip-format-wifi = "{essid} ({signalStrength}%)\n󰇚 {bandwidthDownBytes}  󰕒 {bandwidthUpBytes}";
          tooltip-format-ethernet = "{ifname}\n󰩟 {ipaddr}\n󰓅 {gwaddr}";
          tooltip-format-disconnected = "Disconnected";
          on-click = "kitty -e nmtui";
          interval = 5;
        };

        pulseaudio = {
          format = "{icon} {volume}%";
          format-muted = "󰖁 {volume}%";
          format-icons = {
            headphone = "󰋋";
            headset = "󰋎";
            default = [
              "󰕿"
              "󰖀"
              "󰕾"
            ];
          };
          on-click = "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle";
          on-click-right = "pavucontrol";
          tooltip-format = "{desc}\n{volume}%";
          max-volume = 100;
        };
      };
    };

    style = ''
      * {
          border: none;
          border-radius: 0;
          font-family: Inter, "Symbols Nerd Font", sans-serif;
          font-size: 13px;
          font-weight: 500;
          min-height: 0;
      }
      window#waybar {
          background: #faf4ed;
          color: #575279;
          border-bottom: 2px solid #907aa9;
      }
      #workspaces {
          margin: 0 4px;
      }
      #workspaces button {
          padding: 0 8px;
          background: transparent;
          color: #575279;
          transition: all 0.2s ease;
          font-size: 14px;
      }
      #workspaces button.focused,
      #workspaces button.active {
          color: #907aa9;
          font-weight: 600;
      }
      #workspaces button.visible {
          color: #907aa9;
      }
      #workspaces button.urgent {
          background: #b4637a;
          color: #faf4ed;
      }
      #workspaces button:hover {
          background: #dfdad9;
          color: #575279;
      }
      #custom-nixos {
          padding: 0 6px 0 12px;
          color: #907aa9;
          font-size: 16px;
          font-weight: 700;
      }
      #mode {
          background: #b4637a;
          color: #faf4ed;
          padding: 0 12px;
          margin: 0 4px;
      }
      #clock {
          padding: 0 16px;
          font-weight: 600;
          color: #575279;
      }
      #tray,
      #pulseaudio,
      #network,
      #battery {
          padding: 0 6px;
          color: #575279;
      }
      #network.disconnected {
          color: #797593;
      }
      #pulseaudio.muted {
          color: #797593;
      }
      #battery.warning {
          color: #ea9d34;
      }
      #battery.critical {
          color: #b4637a;
          animation: blink 1s linear infinite;
      }
      @keyframes blink {
          50% {
              opacity: 0.5;
          }
      }
      #tray > .passive {
          -gtk-icon-effect: dim;
      }
      #tray > .needs-attention {
          -gtk-icon-effect: highlight;
      }
    '';
  };
}
