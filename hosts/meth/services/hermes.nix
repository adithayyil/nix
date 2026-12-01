{
  config,
  inputs,
  lib,
  pkgs,
  ...
}:

let
  signalPort = 8280;

  # Account comes from the sops env at runtime, so it stays out of the store.
  signalCliDaemon = pkgs.writeShellScript "signal-cli-hermes" ''
    exec ${lib.getExe pkgs.signal-cli} -a "$SIGNAL_ACCOUNT" daemon --http 127.0.0.1:${toString signalPort}
  '';
in
{
  imports = [ inputs.hermes-agent.nixosModules.default ];

  sops.secrets."hermes/env" = { };

  services.hermes-agent = {
    enable = true;
    addToSystemPackages = true;

    # Backend exposes the public /api/health probe used by uptime-kuma.
    backend.mode = "serve";

    settings = {
      model = {
        provider = "opencode-go";
        default = "opencode-go/longcat-2.5-preview-free";
      };

      fallback_providers = [
        {
          provider = "opencode-go";
          model = "space-bunny-free";
        }
      ];

      agent.max_turns = 100;

      terminal = {
        backend = "local";
        timeout = 180;
      };

      compression = {
        enabled = true;
        threshold = 0.5;
        target_ratio = 0.2;
        protect_last_n = 20;
      };

      tool_output = {
        max_bytes = 50000;
        max_lines = 2000;
      };

      memory = {
        memory_enabled = true;
        user_profile_enabled = true;
      };
    };

    environment.SIGNAL_HTTP_URL = "http://127.0.0.1:${toString signalPort}";

    # gateway keys, read via EnvironmentFile before privileges drop
    environmentFiles = [ config.sops.secrets."hermes/env".path ];

    workingDirectory = "/var/lib/hermes/workspace";

    restart = "always";
    restartSec = 5;
  };

  # Link the account once, with this unit stopped.
  systemd.services.signal-cli = {
    description = "signal-cli daemon for hermes";
    wantedBy = [ "multi-user.target" ];
    after = [ "network-online.target" ];
    wants = [ "network-online.target" ];

    environment.XDG_DATA_HOME = "/var/lib";

    serviceConfig = {
      User = "hermes";
      Group = "hermes";
      StateDirectory = "signal-cli";
      EnvironmentFile = config.sops.secrets."hermes/env".path;
      ExecStart = signalCliDaemon;
      Restart = "on-failure";
      RestartSec = 5;
    };
  };

  systemd.services.hermes-agent = {
    wants = [ "signal-cli.service" ];
    after = [ "signal-cli.service" ];
  };

  # the CLI runs as `adi`, so give it the service group.
  users.users.adi.extraGroups = [ config.services.hermes-agent.group ];
}
