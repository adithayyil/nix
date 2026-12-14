{ config, ... }:

let
  inherit (config.programs.herdr) package;
  piConfig = config.programs.pi-coding-agent.configDir;
  p = import ../palette.nix;
in
{
  programs.herdr = {
    enable = true;
    settings = {
      onboarding = false;

      keys = {
        prefix = "ctrl+a";
        detach = [
          "prefix+d"
          "prefix+q"
        ];
        split_vertical = [
          "prefix+|"
          "prefix+v"
        ];
      };

      theme = {
        name = "rose-pine-dawn";
        custom = {
          # Use the darker Dawn ink for readable text on the active tab.
          accent = "#${p.text}";
          sidebar_bg = "#${p.surface}";
          active_row_bg = "#${p.overlay}";
          selection_bg = "#${p.highlightMed}";
          surface0 = "#${p.base}";
          overlay0 = "#${p.subtleMoon}";
          subtext0 = "#${p.subtleMoon}";
          mauve = "#${p.text}";
        };
      };
      ui = {
        pane_outer_borders = false;
        status_indicators = "symbols";
        tab_bar_right = [ { type = "hostname"; } ];
        toast.delivery = "herdr";
      };

      update = {
        version_check = false;
        manifest_check = false;
      };
      experimental.pane_history = false;
    };
  };

  home.file."${piConfig}/extensions/herdr-agent-state.ts".source =
    "${package}/share/herdr/integrations/pi/herdr-agent-state.ts";
}
