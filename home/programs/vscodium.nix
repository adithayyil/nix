{ config, pkgs, ... }:

{
  programs.vscode = {
    enable = true;
    package = pkgs.vscodium;

    profiles.default = {
      enableUpdateCheck = false;
      enableExtensionUpdateCheck = false;
      extensions = with pkgs.vscode-extensions; [
        vscodevim.vim

        ms-python.python
        rust-lang.rust-analyzer
        golang.go
        jnoortheen.nix-ide

        mvllow.rose-pine
      ];

      userSettings = {
        "editor.fontSize" = 16;
        "editor.fontFamily" = "'CommitMono', 'monospace'";
        "editor.fontLigatures" = true;
        "editor.formatOnSave" = true;
        "editor.minimap.enabled" = false;
        "editor.renderWhitespace" = "selection";

        "workbench.startupEditor" = "none";
        "workbench.colorTheme" = "Rosé Pine Dawn";

        "terminal.integrated.fontFamily" = "'CommitMono'";
        "terminal.integrated.fontSize" = 13;

        "files.trimTrailingWhitespace" = true;
        "files.insertFinalNewline" = true;
        "files.trimFinalNewlines" = true;
      };
    };
  };
}
