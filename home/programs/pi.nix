{
  config,
  pkgs,
  ...
}:

{
  programs.pi-coding-agent = {
    enable = true;

    # nixpkgs ships no npm, which pi shells out to for settings.packages
    extraPackages = [ pkgs.nodejs ];

    configDir = "${config.home.homeDirectory}/nix/home/pi";
  };
}
