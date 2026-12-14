{ config, ... }:

let
  inherit (config.programs.herdr) package;
  piConfig = config.programs.pi-coding-agent.configDir;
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

      # Follow Foot's palette and show where the selected panes are running.
      theme.name = "terminal";
      ui = {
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
