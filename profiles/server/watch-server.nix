{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.services.watch-server;
  stateDir = "watch-server";
  service = "watch-server.service";
  listen = "127.0.0.1:${toString cfg.port}";
  credentials = {
    "config.toml" = "watch/config";
  }
  // lib.optionalAttrs cfg.enableTorBox { "torbox-api-key" = "watch/torbox-api-key"; }
  // lib.optionalAttrs cfg.enableStremio { "stremio-key" = "watch/stremio-key"; };
in
{
  options.services.watch-server = {
    enable = lib.mkEnableOption "the headless watch server";
    publish = lib.mkEnableOption "the watch server on the Cloudflare tunnel";
    enableTorBox = lib.mkEnableOption "TorBox using the watch/torbox-api-key sops secret";
    enableStremio = lib.mkEnableOption "the Stremio install routes using the watch/stremio-key sops secret";
    package = lib.mkOption {
      type = lib.types.package;
      default = pkgs.callPackage ../../pkgs/watch-server { };
      description = "The watch-server package to run.";
    };
    hostName = lib.mkOption {
      type = lib.types.str;
      readOnly = true;
      default = "watch.mangoes.win";
      description = "Public hostname routed by the Cloudflare tunnel when published.";
    };
    port = lib.mkOption {
      type = lib.types.port;
      default = 8092;
      description = "Loopback TCP port for watch-server.";
    };
    tunnelPort = lib.mkOption {
      type = lib.types.port;
      readOnly = true;
      default = 3000;
      description = "Loopback Caddy port for the existing watch tunnel route.";
    };
  };

  config = lib.mkMerge [
    {
      assertions = [
        {
          assertion = !cfg.publish || cfg.enable;
          message = "Enable watch-server before publishing its Cloudflare hostname.";
        }
      ];
    }
    (lib.mkIf cfg.publish {
      services.caddy.virtualHosts."http://:${toString cfg.tunnelPort}".extraConfig = ''
        bind 127.0.0.1
        @legacyPlayer path /jellyfin/web /jellyfin/web/ /jellyfin/web/index.html
        rewrite @legacyPlayer /
        reverse_proxy ${listen}
      '';
    })
    (lib.mkIf cfg.enable {
      sops.secrets = lib.genAttrs (lib.attrValues credentials) (_: {
        restartUnits = [ service ];
      });

      systemd.services.watch-server = {
        description = "watch headless media server";
        wantedBy = [ "multi-user.target" ];
        wants = [ "network-online.target" ];
        after = [ "network-online.target" ];
        serviceConfig = {
          ExecStart = lib.escapeShellArgs [
            (lib.getExe cfg.package)
            "--config"
            "%d/config.toml"
          ];
          DynamicUser = true;
          StateDirectory = stateDir;
          StateDirectoryMode = "0700";
          LoadCredential = lib.mapAttrsToList (
            name: secret: "${name}:${config.sops.secrets.${secret}.path}"
          ) credentials;
          Environment = [
            "WATCH_LISTEN=${listen}"
            "WATCH_DATABASE=%S/${stateDir}/watch.sqlite3"
            "WATCH_PUBLIC_URL=${if cfg.publish then "https://${cfg.hostName}/" else "http://${listen}/"}"
            "WATCH_TRUST_CLOUDFLARE=${lib.boolToString cfg.publish}"
          ]
          ++ lib.optional cfg.enableTorBox "WATCH_TORBOX_API_KEY_FILE=%d/torbox-api-key"
          ++ lib.optional cfg.enableStremio "WATCH_STREMIO_KEY_FILE=%d/stremio-key";
          Restart = "on-failure";
          RestartSec = "5s";
          TimeoutStopSec = "20s";
          UMask = "0077";
          PrivateDevices = true;
          PrivateTmp = true;
          ProtectSystem = "strict";
          ProtectHome = true;
          ProtectKernelTunables = true;
          ProtectKernelModules = true;
          ProtectControlGroups = true;
          NoNewPrivileges = true;
          RestrictAddressFamilies = [
            "AF_UNIX"
            "AF_INET"
            "AF_INET6"
            "AF_NETLINK"
          ];
        };
      };
    })
  ];
}
