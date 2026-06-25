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
  programs.fuzzel = {
    enable = true;

    settings = {
      main = { };

      border = {
        radius = 0;
      };

      colors = {
        background = "${p.base}dd";
        text = "${p.text}ff";
        prompt = "${p.subtle}ff";
        placeholder = "${p.muted}ff";
        input = "${p.text}ff";
        match = "${p.iris}ff";
        selection = "${p.highlightMed}ff";
        selection-text = "${p.text}ff";
        selection-match = "${p.iris}ff";
        counter = "${p.muted}ff";
        border = "${p.iris}ff";
      };
    };
  };
}
