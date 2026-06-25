{ config, pkgs, ... }:

let
  p = import ../palette.nix;
in
{
  services.mako = {
    enable = true;

    settings = {
      background-color = "#${p.base}";
      text-color = "#${p.text}";
      border-color = "#${p.iris}";
      progress-color = "over #${p.muted}";

      anchor = "top-right";
      width = 350;
      height = 150;
      margin = "10";
      padding = "15";
      border-size = 2;
      border-radius = 0;

      icons = true;
      max-icon-size = 48;

      default-timeout = 5000;
      ignore-timeout = false;

      font = "Inter 11";

      group-by = "app-name";

      "urgency=low" = {
        border-color = "#${p.muted}";
        default-timeout = 3000;
      };

      "urgency=normal" = {
        border-color = "#${p.iris}";
        default-timeout = 5000;
      };

      "urgency=critical" = {
        border-color = "#${p.love}";
        background-color = "#${p.love}";
        text-color = "#${p.base}";
        default-timeout = 0;
      };
    };
  };
}
