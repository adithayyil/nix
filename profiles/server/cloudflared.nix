{ config, lib, ... }:

let
  tunnelId = "b5601f71-3e24-45bd-b7ee-28656611c0ac";
  watchServer = config.services.watch-server;

  ingress = {
    "vault.mangoes.win" = "http://localhost:80";
    "store.mangoes.win" = "http://localhost:8080";
    "status.mangoes.win" = "http://localhost:3001";
    "stream.mangoes.win" = "http://localhost:8000";
    "flipp.adithayyil.com" = "http://localhost:8081";
    "dense.mangoes.win" = "http://localhost:8090";
    "ssh.mangoes.win" = "ssh://localhost:22";
  }
  // lib.optionalAttrs watchServer.publish {
    ${watchServer.hostName} = "http://127.0.0.1:${toString watchServer.tunnelPort}";
  };
in
{
  sops.secrets."cloudflared/credentials" = { };

  services.cloudflared = {
    enable = true;
    tunnels.${tunnelId} = {
      credentialsFile = config.sops.secrets."cloudflared/credentials".path;
      default = "http_status:404";
      inherit ingress;
    };
  };

  systemd.services."cloudflared-tunnel-${tunnelId}" = {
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
