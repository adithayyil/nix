{
  services.caddy = {
    enable = true;

    virtualHosts."http://vault.mangoes.win".extraConfig = ''
      reverse_proxy 127.0.0.1:8222
    '';
  };
}
