{
  config,
  lib,
  pkgs,
  ...
}:

{
  services.caddy = {
    enable = true;

    virtualHosts.":80".extraConfig = ''
      reverse_proxy 127.0.0.1:8222
    '';

    # `watch` distribution
    #     /        -> the script
    #     /install -> installer
    virtualHosts."http://watch.mangoes.win".extraConfig = ''
      root * ${
        pkgs.linkFarm "watch-www" {
          "watch" = ../../scripts/watch/watch.sh;
          "install" = ../../scripts/watch/install.sh;
        }
      }
      @root path /
      rewrite @root /watch
      file_server
    '';
  };
}
