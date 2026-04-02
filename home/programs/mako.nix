{ config, pkgs, ... }:

{
  services.mako = {
    enable = true;

    settings = {
      background-color = "#faf4ed";
      text-color = "#575279";
      border-color = "#907aa9";
      progress-color = "over #9893a5";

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
        border-color = "#9893a5";
        default-timeout = 3000;
      };

      "urgency=normal" = {
        border-color = "#907aa9";
        default-timeout = 5000;
      };

      "urgency=critical" = {
        border-color = "#b4637a";
        background-color = "#b4637a";
        text-color = "#faf4ed";
        default-timeout = 0;
      };
    };
  };
}
