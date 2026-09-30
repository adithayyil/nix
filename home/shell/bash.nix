{
  config,
  ...
}:

{
  programs.bash = {
    enable = true;

    historyControl = [
      "ignoredups"
      "ignorespace"
    ];
    shellAliases = {
      charge-full = "sudo tlp fullcharge";
      charge-default = "sudo tlp setcharge";
    };

    historyFile = "${config.home.homeDirectory}/.bash_history";
    historyFileSize = 10000;
    historySize = 10000;

    initExtra = ''
      bind 'set completion-ignore-case on'
      bind 'set show-all-if-ambiguous on'
      export NPM_CONFIG_PREFIX="$HOME/.npm-global"
      export PATH="$HOME/.npm-global/bin:$PATH"

      # sops-nix writes this 0400 dotenv; every shell needs it so the agent CLIs
      # inherit the provider keys
      if [ -r "${config.xdg.configHome}/agent.env" ]; then
        . "${config.xdg.configHome}/agent.env"
      fi
    '';
  };

  programs.starship = {
    enable = true;
    settings = {
      character = {
        success_symbol = "[\\$ ](bold green)";
        error_symbol = "[\\$ ](bold red)";
      };
    };
  };
}
