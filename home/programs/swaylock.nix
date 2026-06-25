{ config, pkgs, ... }:

let
  p = import ../palette.nix;
in
{
  programs.swaylock = {
    enable = true;
    package = pkgs.swaylock-effects;
    settings = {
      color = p.base;

      clock = true;
      timestr = "%H:%M";
      datestr = "%a, %d %b";

      ring-color = p.muted;
      ring-ver-color = p.iris;
      ring-wrong-color = p.love;
      ring-clear-color = p.gold;

      inside-color = p.base;
      inside-ver-color = p.iris;
      inside-wrong-color = p.love;
      inside-clear-color = p.base;

      line-color = p.base;
      line-ver-color = p.base;
      line-wrong-color = p.base;
      line-clear-color = p.base;

      text-color = p.text;
      text-ver-color = p.text;
      text-wrong-color = p.text;
      text-clear-color = p.text;

      key-hl-color = p.iris;
      bs-hl-color = p.love;

      separator-color = p.muted;

      indicator-radius = 100;
      indicator-thickness = 10;

      show-failed-attempts = true;
      indicator-idle-visible = true;

      font = "Inter";
      font-size = 24;
    };
  };
}
