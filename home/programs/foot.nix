{ ... }:

let
  p = import ../palette.nix;
  palette = {
    alpha = 1.0;
    foreground = p.text;
    background = p.base;
    selection-foreground = p.text;
    selection-background = p.highlightMed;
    urls = p.iris;

    regular0 = p.overlay;
    regular1 = p.love;
    regular2 = p.pine;
    regular3 = p.gold;
    regular4 = p.foam;
    regular5 = p.iris;
    regular6 = p.rose;
    regular7 = p.text;

    bright0 = p.muted;
    bright1 = p.love;
    bright2 = p.pine;
    bright3 = p.gold;
    bright4 = p.foam;
    bright5 = p.iris;
    bright6 = p.rose;
    bright7 = p.text;
  };
in
{
  programs.foot = {
    enable = true;

    settings = {
      main = {
        font = "CommitMono:size=13";
        pad = "3x3";
        dpi-aware = "yes";
      };

      cursor.style = "block";

      colors-dark = palette;
      colors-light = palette;
    };
  };
}
