{
  config,
  lib,
  pkgs,
  ...
}:

let
  configDir = "${config.home.homeDirectory}/nix/home/pi";
in
{
  programs.pi-coding-agent = {
    enable = true;

    # nixpkgs ships no npm, which pi shells out to for settings.packages
    extraPackages = [ pkgs.nodejs ];

    configDir = configDir;

    package = pkgs.pi-coding-agent.overrideAttrs (prev: {
      postFixup = (prev.postFixup or "") + ''
        wrapProgram $out/bin/pi --set PI_CODING_AGENT_DIR ${lib.escapeShellArg configDir}
      '';
    });
  };
}
