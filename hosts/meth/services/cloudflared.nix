{
  config,
  lib,
  pkgs,
  ...
}:

let
  tunnelId = "b5601f71-3e24-45bd-b7ee-28656611c0ac";
  tunnelUnit = "cloudflared-tunnel-${tunnelId}";
  tunnel = config.services.cloudflared.tunnels.${tunnelId};
  watchAccess = config.services.aiostreams.watchAccess;

  # The upstream NixOS module does not expose originRequest.access.
  accessConfig = (pkgs.formats.json { }).generate "cloudflared-watch.json" {
    tunnel = tunnelId;
    credentials-file = "/run/credentials/${tunnelUnit}.service/credentials.json";
    ingress =
      lib.mapAttrsToList (
        hostname: service:
        {
          inherit hostname service;
        }
        // lib.optionalAttrs (hostname == "watch.mangoes.win") {
          originRequest.access = {
            required = true;
            inherit (watchAccess) teamName;
            audTag = [ watchAccess.audience ];
          };
        }
      ) tunnel.ingress
      ++ [ { service = tunnel.default; } ];
  };
in
{
  options.services.aiostreams.watchAccess = lib.mkOption {
    description = "Optional Cloudflare Access JWT validation for watch.mangoes.win.";
    default = null;
    type = lib.types.nullOr (
      lib.types.submodule {
        options = {
          teamName = lib.mkOption {
            type = lib.types.strMatching "[a-z0-9][a-z0-9-]*";
            description = "Team name without the .cloudflareaccess.com suffix.";
          };
          audience = lib.mkOption {
            type = lib.types.strMatching "[a-f0-9]{64}";
            description = "Application Audience (AUD) tag for watch.mangoes.win.";
          };
        };
      }
    );
  };

  config = {
    sops.secrets."cloudflared/credentials" = { };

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
      after = [ "network-online.target" ];
      wants = [ "network-online.target" ];
      # network-online can fire before DNS is actually reachable.
      startLimitIntervalSec = 0;
      serviceConfig = {
        Restart = lib.mkForce "always";
        RestartSec = 10;
        ExecStart = lib.mkIf (watchAccess != null) (
          lib.mkForce (
            "${lib.getExe config.services.cloudflared.package} tunnel --config=${accessConfig} --no-autoupdate run"
          )
        );
      };
    };
  };
}
