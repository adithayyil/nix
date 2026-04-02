{ config, pkgs, ... }:

{
  programs.swaylock = {
    enable = true;
    package = pkgs.swaylock-effects;
    settings = {
      color = "faf4ed";

      clock = true;
      timestr = "%H:%M";
      datestr = "%a, %d %b";

      ring-color = "9893a5";
      ring-ver-color = "907aa9";
      ring-wrong-color = "b4637a";
      ring-clear-color = "ea9d34";

      inside-color = "faf4ed";
      inside-ver-color = "907aa9";
      inside-wrong-color = "b4637a";
      inside-clear-color = "faf4ed";

      line-color = "faf4ed";
      line-ver-color = "faf4ed";
      line-wrong-color = "faf4ed";
      line-clear-color = "faf4ed";

      text-color = "575279";
      text-ver-color = "575279";
      text-wrong-color = "575279";
      text-clear-color = "575279";

      key-hl-color = "907aa9";
      bs-hl-color = "b4637a";

      separator-color = "9893a5";

      indicator-radius = 100;
      indicator-thickness = 10;

      show-failed-attempts = true;
      indicator-idle-visible = true;

      font = "Inter";
      font-size = 24;
    };
  };
}
