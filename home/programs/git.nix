{
  config,
  lib,
  pkgs,
  ...
}:

{
  programs.git = {
    enable = true;
    settings = {
      user.name = "adithayyil";
      user.email = "adithayyil@proton.me";
      user.signingkey = "FD32E78CD59AD4ED";
      init.defaultBranch = "main";
      commit.gpgsign = true;
      tag.gpgsign = true;
      url."git@github.com:".insteadOf = "https://github.com/";
    };
  };

  programs.gpg = {
    enable = true;
    settings.pinentry-mode = "loopback";
  };

  services.gpg-agent = {
    enable = true;
    pinentry.package = pkgs.pinentry-curses;
    defaultCacheTtl = 86400;
    maxCacheTtl = 86400;
    extraConfig = "allow-loopback-pinentry";
  };
}
