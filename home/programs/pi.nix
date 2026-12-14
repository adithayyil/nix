{
  config,
  lib,
  pkgs,
  ...
}:

{
  programs.pi-coding-agent = {
    enable = true;
    extraPackages = [ pkgs.nodejs ]; # Pi uses npm to manage its packages.
    mutableSettings = true;
    settings = {
      defaultProvider = "openai";
      defaultModel = "gpt-6.2-sol";
      defaultTools = [
        "read"
        "bash"
        "edit"
        "write"
        "grep"
        "find"
        "ls"
      ];
      packages = [
        "npm:pi-mcp-adapter"
        "npm:pi-web-access"
        "npm:pi-observational-memory"
        "npm:pi-subagents"
        "npm:pi-provider-kiro"
      ];
      extensions = [ "-builtin:mcp" ];
      theme = "light";
      editorPaddingX = 3;
      tuiMode = "fullscreen";
      fullscreenScrollbar = "auto";
      hideThinkingBlock = true;
      observational-memory = {
        model = {
          provider = "openai";
          id = "gpt-6-luna";
          thinking = "low";
        };
        observeAfterTokens = 20000;
        reflectAfterTokens = 40000;
        observationsPoolMaxTokens = 10000;
      };
      retry = {
        enabled = true;
        maxRetries = 10000;
        baseDelayMs = 2000;
        maxAgentDelayMs = 60000;
      };
    };
    models = lib.importJSON ../pi/models.json;
  };

  home.file."${config.programs.pi-coding-agent.configDir}/web-search.json".source =
    ../pi/web-search.json;
}
