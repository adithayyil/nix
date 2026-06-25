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
  programs.zathura = {
    enable = true;
    options = {
      default-bg = "#${p.base}";
      default-fg = "#${p.text}";
      statusbar-fg = "#${p.muted}";
      statusbar-bg = "#${p.surface}";
      inputbar-bg = "#${p.subtleMoon}";
      inputbar-fg = "#${p.base}";
      notification-bg = "#${p.subtleMoon}";
      notification-fg = "#${p.base}";
      notification-error-bg = "#${p.subtleMoon}";
      notification-error-fg = "#${p.gold}";
      notification-warning-bg = "#${p.subtleMoon}";
      notification-warning-fg = "#${p.gold}";
      highlight-color = "rgba(180,99,122,0.5)";
      highlight-active-color = "rgba(215,130,126,0.5)";
      completion-bg = "#${p.subtleMoon}";
      completion-fg = "#${p.rose}";
      completion-highlight-fg = "#${p.text}";
      completion-highlight-bg = "#${p.rose}";
      recolor-lightcolor = "#${p.base}";
      recolor-darkcolor = "#${p.text}";
      recolor = false;
      recolor-keephue = false;
      index-bg = "#${p.base}";
      index-fg = "#${p.text}";
      index-active-bg = "#${p.subtleMoon}";
      index-active-fg = "#${p.base}";
    };
  };
}
