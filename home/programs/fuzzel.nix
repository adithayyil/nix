{
  config,
  pkgs,
  lib,
  ...
}:

{
  programs.fuzzel = {
    enable = true;

    settings = {
      main = { };

      border = {
        radius = 0;
      };

      colors = {
        background = "faf4eddd";
        text = "575279ff";
        prompt = "797593ff";
        placeholder = "9893a5ff";
        input = "575279ff";
        match = "907aa9ff";
        selection = "dfdad9ff";
        selection-text = "575279ff";
        selection-match = "907aa9ff";
        counter = "9893a5ff";
        border = "907aa9ff";
      };
    };
  };
}
