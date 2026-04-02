{
  config,
  pkgs,
  lib,
  ...
}:

{
  programs.zathura = {
    enable = true;
    options = {
      default-bg = "#faf4ed";
      default-fg = "#575279";
      statusbar-fg = "#9893a5";
      statusbar-bg = "#fffaf3";
      inputbar-bg = "#6e6a86";
      inputbar-fg = "#faf4ed";
      notification-bg = "#6e6a86";
      notification-fg = "#faf4ed";
      notification-error-bg = "#6e6a86";
      notification-error-fg = "#ea9d34";
      notification-warning-bg = "#6e6a86";
      notification-warning-fg = "#ea9d34";
      highlight-color = "rgba(180,99,122,0.5)";
      highlight-active-color = "rgba(215,130,126,0.5)";
      completion-bg = "#6e6a86";
      completion-fg = "#d7827e";
      completion-highlight-fg = "#575279";
      completion-highlight-bg = "#d7827e";
      recolor-lightcolor = "#faf4ed";
      recolor-darkcolor = "#575279";
      recolor = false;
      recolor-keephue = false;
      index-bg = "#faf4ed";
      index-fg = "#575279";
      index-active-bg = "#6e6a86";
      index-active-fg = "#faf4ed";
    };
  };
}
