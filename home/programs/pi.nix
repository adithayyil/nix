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

    # pi rewrites settings.json wholesale, and a home-manager symlink turns every
    # in-session change into a silently swallowed EROFS (earendil-works/pi#10168).
    # Point pi at the repo instead: its writes are git changes, and
    # home/pi/.gitignore allowlists which of them are committable.
    configDir = "${config.home.homeDirectory}/nix/home/pi";
  };
}
