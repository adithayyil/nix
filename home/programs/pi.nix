{
  pkgs,
  ...
}:

{
  programs.pi-coding-agent = {
    enable = true;

    # nixpkgs ships no npm, which pi shells out to for settings.packages
    extraPackages = [ pkgs.nodejs ];

    settings = {
      defaultProvider = "opencode-go";

      defaultTools = [
        "+grep"
        "+find"
        "+ls"
      ];

      packages = [
        "npm:pi-mcp-adapter"
        "npm:pi-subagents"
        "npm:@diegopetrucci/pi-notify"
      ];
    };
  };
}
