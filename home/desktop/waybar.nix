{
  config,
  pkgs,
  lib,
  ...
}:

let
  p = import ../palette.nix;
in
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
              months = "<span color='#${p.muted}'><b>{}</b></span>";
              days = "<span color='#${p.muted}'><b>{}</b></span>";
              weeks = "<span color='#${p.subtle}'><b>W{}</b></span>";
              weekdays = "<span color='#${p.rose}'><b>{}</b></span>";
              today = "<span color='#${p.iris}'><b><u>{}</u></b></span>";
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
          on-click = "foot -e nmtui";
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
          background: #${p.base};
          color: #${p.text};
          border-bottom: 2px solid #${p.iris};
      }
      #workspaces {
          margin: 0 4px;
      }
      #workspaces button {
          padding: 0 8px;
          background: transparent;
          color: #${p.text};
          transition: all 0.2s ease;
          font-size: 14px;
      }
      #workspaces button.focused,
      #workspaces button.active {
          color: #${p.iris};
          font-weight: 600;
      }
      #workspaces button.visible {
          color: #${p.iris};
      }
      #workspaces button.urgent {
          background: #${p.love};
          color: #${p.base};
      }
      #workspaces button:hover {
          background: #${p.highlightMed};
          color: #${p.text};
      }
      #custom-nixos {
          padding: 0 6px 0 12px;
          color: #${p.iris};
          font-size: 16px;
          font-weight: 700;
      }
      #mode {
          background: #${p.love};
          color: #${p.base};
          padding: 0 12px;
          margin: 0 4px;
      }
      #clock {
          padding: 0 16px;
          font-weight: 600;
          color: #${p.text};
      }
      #tray,
      #pulseaudio,
      #network,
      #battery {
          padding: 0 6px;
          color: #${p.text};
      }
      #network.disconnected {
          color: #${p.subtle};
      }
      #pulseaudio.muted {
          color: #${p.subtle};
      }
      #battery.warning {
          color: #${p.gold};
      }
      #battery.critical {
          color: #${p.love};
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
