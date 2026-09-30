{
  pkgs,
  ...
}:

{
  programs.opencode = {
    enable = true;

    settings.plugin = [ "opencode-direnv" ];
  };
}
