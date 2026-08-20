{
  config,
  lib,
  pkgs,
  ragtag,
  ...
}:

let
  cfg = config.services.ragtag;
  ragtagPkg = ragtag.packages.${pkgs.system}.default;
  llamaRpcPkg = ragtag.packages.${pkgs.system}.llama-cpp-rpc;
in
{
  options.services.ragtag = {
    enable = lib.mkEnableOption "ragtag distributed LLM cluster";

    role = lib.mkOption {
      type = lib.types.enum [
        "coordinator"
        "node"
        "both"
      ];
      default = "node";
      description = "Whether this host runs the coordinator, a worker node, or both.";
    };

    package = lib.mkOption {
      type = lib.types.package;
      default = ragtagPkg;
      description = "ragtag package to use.";
    };

    llamaCpp = lib.mkOption {
      type = lib.types.package;
      default = llamaRpcPkg;
      description = "llama.cpp RPC build containing llama-server and llama-rpc-server.";
    };

    user = lib.mkOption {
      type = lib.types.str;
      default = "adi";
      description = "User the services run as.";
    };

    group = lib.mkOption {
      type = lib.types.str;
      default = "users";
      description = "Group the services run as.";
    };

    dataDir = lib.mkOption {
      type = lib.types.str;
      default = "/srv/ragtag";
      description = "Working / data directory for the services.";
    };

    coordinator = lib.mkOption {
      type = lib.types.str;
      default = "127.0.0.1:50051";
      description = "gRPC address of the coordinator (for nodes).";
    };

    grpc = lib.mkOption {
      type = lib.types.str;
      default = "127.0.0.1:50051";
      description = "gRPC listen address (for the coordinator).";
    };

    http = lib.mkOption {
      type = lib.types.str;
      default = "127.0.0.1:3000";
      description = "HTTP listen address (for the coordinator).";
    };

    model = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      description = "Path to the GGUF model file (coordinator only).";
    };

    totalLayers = lib.mkOption {
      type = lib.types.ints.unsigned;
      default = 22;
      description = "Number of transformer layers in the model.";
    };

    bytesPerLayer = lib.mkOption {
      type = lib.types.ints.unsigned;
      default = 30000000;
      description = "Estimated bytes per layer (scheduler RAM accounting).";
    };

    nodeId = lib.mkOption {
      type = lib.types.str;
      default = "";
      description = "Fixed node UUID. Empty means auto-generate.";
    };

    hostname = lib.mkOption {
      type = lib.types.str;
      default = config.networking.hostName;
      description = "Hostname advertised by the node.";
    };

    rpcAddr = lib.mkOption {
      type = lib.types.str;
      default = "127.0.0.1:50052";
      description = ''
        Address advertised as this node's llama-rpc-server endpoint.
        The port is used for binding and advertising; the IP is overridden when
        advertise-host is "auto".
      '';
    };

    listen = lib.mkOption {
      type = lib.types.str;
      default = "0.0.0.0:50060";
      description = ''
        Bind address for the ring transport server. 0.0.0.0 accepts both
        direct LAN connections and reverse-forwarded tunnel connections.
      '';
    };

    advertiseHost = lib.mkOption {
      type = lib.types.str;
      default = "auto";
      description = ''
        IP or "auto" to advertise via mDNS and heartbeats. "auto" picks the
        local IP on the same subnet as the discovered coordinator, falling back
        to 127.0.0.1 for tunnel mode.
      '';
    };

    freeRamBytes = lib.mkOption {
      type = lib.types.nullOr lib.types.ints.unsigned;
      default = null;
      description = "Override free RAM reported by the node.";
    };

    tokensPerSec = lib.mkOption {
      type = lib.types.nullOr lib.types.float;
      default = null;
      description = "Override tokens/sec profile reported by the node.";
    };

    llamaRpcServer = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Whether to spawn the llama-rpc-server worker.";
    };

    llamaServerBinary = lib.mkOption {
      type = lib.types.str;
      default = "llama-server";
      description = "llama-server binary name or path.";
    };

    llamaHost = lib.mkOption {
      type = lib.types.str;
      default = "127.0.0.1";
      description = "llama-server HTTP bind host.";
    };

    llamaPort = lib.mkOption {
      type = lib.types.port;
      default = 18081;
      description = "llama-server HTTP bind port.";
    };

    llamaNgpuLayers = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = "0";
      description = "llama-server --n-gpu-layers value. `0` for CPU-only, `all` for full offload, `null` to omit.";
    };

    specDraftModel = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      description = "Path to a smaller draft GGUF model for speculative decoding (coordinator only).";
    };

    specDraftNMax = lib.mkOption {
      type = lib.types.ints.unsigned;
      default = 3;
      description = "Maximum number of draft tokens to generate per step.";
    };

    specType = lib.mkOption {
      type = lib.types.str;
      default = "draft-simple";
      description = "Speculative decoding type. Check `llama-server --help` for valid values.";
    };

    llamaDevice = lib.mkOption {
      type = lib.types.str;
      default = "CPU";
      description = "llama-rpc-server --device value.";
    };

    tunnel.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "Run an autossh tunnel to the coordinator (for remote nodes).";
    };

    tunnel.coordinatorSsh = lib.mkOption {
      type = lib.types.str;
      default = "meth";
      description = "SSH host to use for the autossh tunnel.";
    };

    tunnel.localGrpc = lib.mkOption {
      type = lib.types.port;
      default = 50051;
      description = "Local port on the node that forwards to the coordinator gRPC.";
    };

    tunnel.localHttp = lib.mkOption {
      type = lib.types.port;
      default = 3000;
      description = "Local port on the node that forwards to the coordinator HTTP.";
    };

    tunnel.reverseRpc = lib.mkOption {
      type = lib.types.port;
      default = 50053;
      description = "Remote coordinator port that forwards back to this node's llama-rpc-server.";
    };

    tunnel.reverseRing = lib.mkOption {
      type = lib.types.port;
      default = 50060;
      description = "Remote coordinator port that forwards back to this node's ring transport.";
    };

    openFirewall = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "Open coordinator ports in the firewall.";
    };
  };

  config = lib.mkIf cfg.enable {
    systemd.tmpfiles.rules = [
      "d '${cfg.dataDir}' 0750 ${cfg.user} ${cfg.group} - -"
      "d '${cfg.dataDir}/models' 0750 ${cfg.user} ${cfg.group} - -"
    ];

    environment.systemPackages = [
      cfg.package
      cfg.llamaCpp
    ];

    networking.firewall.allowedTCPPorts = lib.mkIf cfg.openFirewall (
      lib.optionals (cfg.role == "coordinator" || cfg.role == "both") [
        (lib.toInt (lib.last (lib.splitString ":" cfg.grpc)))
        (lib.toInt (lib.last (lib.splitString ":" cfg.http)))
      ]
      ++ lib.optionals (cfg.role == "node" || cfg.role == "both") [
        (lib.toInt (lib.last (lib.splitString ":" cfg.rpcAddr)))
        (lib.toInt (lib.last (lib.splitString ":" cfg.listen)))
      ]
    );

    systemd.services.ragtag-coordinator = lib.mkIf (cfg.role == "coordinator" || cfg.role == "both") {
      description = "ragtag coordinator";
      after = [ "network.target" ];
      wantedBy = [ "multi-user.target" ];
      environment = {
        PATH = lib.mkForce (
          lib.makeBinPath [
            cfg.package
            cfg.llamaCpp
          ]
        );
      };
      serviceConfig = {
        Type = "simple";
        User = cfg.user;
        Group = cfg.group;
        WorkingDirectory = cfg.dataDir;
        ExecStart =
          let
            listenHost = lib.head (lib.splitString ":" cfg.grpc);
            listenPort = lib.last (lib.splitString ":" cfg.grpc);
            httpHost = lib.head (lib.splitString ":" cfg.http);
            httpPort = lib.last (lib.splitString ":" cfg.http);
          in
          lib.concatStringsSep " " (
            [
              "${cfg.package}/bin/ragtag-coordinator"
              "--grpc"
              "${listenHost}:${listenPort}"
              "--http"
              "${httpHost}:${httpPort}"
              "--hostname"
              cfg.hostname
              "--advertise-host"
              cfg.advertiseHost
              "--total-layers"
              (toString cfg.totalLayers)
              "--bytes-per-layer"
              (toString cfg.bytesPerLayer)
              "--llama-server-binary"
              cfg.llamaServerBinary
              "--llama-host"
              cfg.llamaHost
              "--llama-port"
              (toString cfg.llamaPort)
            ]
            ++ lib.optional (cfg.model != null) "--model ${cfg.model}"
            ++ lib.optional (cfg.llamaNgpuLayers != null) "--llama-n-gpu-layers ${cfg.llamaNgpuLayers}"
            ++ lib.optional (cfg.specDraftModel != null) "--spec-draft-model ${cfg.specDraftModel}"
            ++ lib.optional (cfg.specDraftModel != null) "--spec-draft-n-max ${toString cfg.specDraftNMax}"
            ++ lib.optional (cfg.specDraftModel != null) "--spec-type ${cfg.specType}"
          );
        Restart = "on-failure";
      };
    };

    systemd.services.ragtag-node = lib.mkIf (cfg.role == "node" || cfg.role == "both") {
      description = "ragtag worker node";
      after = [
        "network.target"
      ]
      ++ lib.optional cfg.tunnel.enable "ragtag-tunnel.service"
      ++ lib.optional (cfg.role == "both") "ragtag-coordinator.service";
      wants =
        lib.optional cfg.tunnel.enable "ragtag-tunnel.service"
        ++ lib.optional (cfg.role == "both") "ragtag-coordinator.service";
      wantedBy = [ "multi-user.target" ];
      environment = {
        PATH = lib.mkForce (
          lib.makeBinPath [
            cfg.package
            cfg.llamaCpp
          ]
        );
        HOME = "/home/${cfg.user}";
      };
      serviceConfig = {
        Type = "simple";
        User = cfg.user;
        Group = cfg.group;
        WorkingDirectory = cfg.dataDir;
        ExecStart = lib.concatStringsSep " " (
          [
            "${cfg.package}/bin/ragtag-node"
            "--coordinator"
            cfg.coordinator
            "--listen"
            cfg.listen
            "--advertise-host"
            cfg.advertiseHost
            "--rpc-addr"
            cfg.rpcAddr
            "--hostname"
            cfg.hostname
          ]
          ++ lib.optional (cfg.nodeId != "") "--node-id ${cfg.nodeId}"
          ++ lib.optional (cfg.freeRamBytes != null) "--free-ram-bytes ${toString cfg.freeRamBytes}"
          ++ lib.optional (cfg.tokensPerSec != null) "--tokens-per-sec ${toString cfg.tokensPerSec}"
          ++ lib.optional cfg.llamaRpcServer "--llama-rpc-server llama-rpc-server"
          ++ lib.optional cfg.llamaRpcServer "--llama-device ${cfg.llamaDevice}"
        );
        Restart = "on-failure";
      };
    };

    systemd.services.ragtag-tunnel = lib.mkIf (cfg.role == "node" && cfg.tunnel.enable) {
      description = "ragtag SSH tunnel to coordinator";
      after = [ "network.target" ];
      wantedBy = [ "multi-user.target" ];
      environment = {
        HOME = "/home/${cfg.user}";
        AUTOSSH_PORT = "0";
        PATH = lib.mkForce (
          lib.makeBinPath [
            pkgs.openssh
            pkgs.cloudflared
            pkgs.autossh
          ]
        );
      };
      serviceConfig = {
        Type = "simple";
        User = cfg.user;
        Group = cfg.group;
        Restart = "always";
        RestartSec = 10;
        ExecStart = lib.concatStringsSep " " [
          "${pkgs.autossh}/bin/autossh"
          "-M 0"
          "-o ServerAliveInterval=30"
          "-o ServerAliveCountMax=3"
          "-o ExitOnForwardFailure=yes"
          "-N"
          "-L 127.0.0.1:${toString cfg.tunnel.localGrpc}:${cfg.coordinator}"
          "-L 127.0.0.1:${toString cfg.tunnel.localHttp}:127.0.0.1:3000"
          "-R 127.0.0.1:${toString cfg.tunnel.reverseRpc}:127.0.0.1:${lib.last (lib.splitString ":" cfg.rpcAddr)}"
          "-R 127.0.0.1:${toString cfg.tunnel.reverseRing}:127.0.0.1:${lib.last (lib.splitString ":" cfg.listen)}"
          cfg.tunnel.coordinatorSsh
        ];
      };
    };
  };
}
