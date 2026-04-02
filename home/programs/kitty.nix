{
  config,
  pkgs,
  lib,
  ...
}:

{
  programs.kitty = {
    enable = true;

    font = {
      name = "CommitMono";
      size = 13;
    };

    settings = {
      cursor_shape = "block";

      window_padding_width = 3;
      hide_window_decorations = "yes";

      tab_bar_style = "powerline";
      tab_powerline_style = "slanted";

      foreground = "#575279";
      background = "#faf4ed";
      selection_foreground = "#575279";
      selection_background = "#dfdad9";

      cursor = "#cecacd";
      cursor_text_color = "#575279";

      url_color = "#907aa9";

      active_border_color = "#286983";
      inactive_border_color = "#dfdad9";

      active_tab_foreground = "#575279";
      active_tab_background = "#f2e9e1";
      inactive_tab_foreground = "#9893a5";
      inactive_tab_background = "#faf4ed";

      mark1_foreground = "#faf4ed";
      mark1_background = "#907aa9";
      mark2_foreground = "#faf4ed";
      mark2_background = "#286983";
      mark3_foreground = "#faf4ed";
      mark3_background = "#56949f";

      color0 = "#f2e9e1";
      color8 = "#9893a5";

      color1 = "#b4637a";
      color9 = "#b4637a";

      color2 = "#286983";
      color10 = "#286983";

      color3 = "#ea9d34";
      color11 = "#ea9d34";

      color4 = "#56949f";
      color12 = "#56949f";

      color5 = "#907aa9";
      color13 = "#907aa9";

      color6 = "#d7827e";
      color14 = "#d7827e";

      color7 = "#575279";
      color15 = "#575279";
    };
  };
}
