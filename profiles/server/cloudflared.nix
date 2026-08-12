{ config, lib, ... }:

{
  services.cloudflared = {
    enable = true;
    tunnels = {
      "b5601f71-3e24-45bd-b7ee-28656611c0ac" = {
        credentialsFile = config.sops.secrets."cloudflared/credentials".path;
        default = "http_status:404";

        ingress = {
          "vault.adithayyil.com" = "http://localhost:80";
          "store.adithayyil.com" = "http://localhost:8080";
          "monitor.adithayyil.com" = "http://localhost:3001";
          "watch.mangoes.win" = "http://localhost:80";
          "comet.mangoes.win" = "http://localhost:8000";
          "ssh.mangoes.win" = "ssh://localhost:22";
        };
      };
    };
  };

  systemd.services.cloudflared-tunnel-b5601f71-3e24-45bd-b7ee-28656611c0ac = {
    after = [ "network-online.target" ];
    wants = [ "network-online.target" ];
    # network-online can fire before DNS is actually reachable; keep retrying
    # instead of giving up after the default 5-in-10s burst.
    serviceConfig = {
      Restart = lib.mkForce "always";
      RestartSec = 10;
      StartLimitIntervalSec = 0;
    };
  };
}
