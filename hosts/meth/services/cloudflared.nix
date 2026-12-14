{ config, lib, ... }:

let
  tunnelId = "b5601f71-3e24-45bd-b7ee-28656611c0ac";
  tunnelUnit = "cloudflared-tunnel-${tunnelId}";
in
{
  sops.secrets."cloudflared/credentials".restartUnits = [ "${tunnelUnit}.service" ];

  services.cloudflared = {
    enable = true;
    tunnels.${tunnelId} = {
      credentialsFile = config.sops.secrets."cloudflared/credentials".path;
      default = "http_status:404";
      ingress = {
        "vault.mangoes.win" = "http://localhost:80";
        "store.mangoes.win" = "http://localhost:8080";
        "status.mangoes.win" = "http://localhost:3001";
        "stream.mangoes.win" = "http://localhost:8000";
        "watch.mangoes.win" = "http://127.0.0.1:3000";
        "flipp.adithayyil.com" = "http://localhost:8081";
        "ssh.mangoes.win" = "ssh://localhost:22";
      };
    };
  };

  systemd.services.${tunnelUnit} = {
    # network-online can fire before DNS is actually reachable.
    startLimitIntervalSec = 0;
    serviceConfig = {
      Restart = lib.mkForce "always";
      RestartSec = 10;
    };
  };
}
