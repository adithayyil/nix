{ lib, pkgs, ... }:

let
  recovery = pkgs.writeShellApplication {
    name = "wifi-recovery";
    runtimeInputs = [
      pkgs.networkmanager
      pkgs.iputils
    ];
    text = builtins.readFile ../../scripts/wifi-recovery.sh;
  };
in
{
  systemd.timers.wifi-recovery = {
    description = "Periodically check the Wi-Fi gateway";
    wantedBy = [ "timers.target" ];
    timerConfig = {
      OnActiveSec = "2min";
      OnUnitInactiveSec = "1min";
      AccuracySec = "5s";
    };
  };

  systemd.services.wifi-recovery = {
    description = "Reconnect Wi-Fi after repeated gateway failures";
    after = [ "NetworkManager.service" ];
    environment.LC_ALL = "C";
    serviceConfig = {
      Type = "oneshot";
      ExecStart = "${lib.getExe recovery} wlp2s0";
      TimeoutStartSec = "1min";
      RuntimeDirectory = "wifi-recovery";
      RuntimeDirectoryMode = "0700";
      RuntimeDirectoryPreserve = "yes";
      ProtectSystem = "strict";
      ProtectHome = true;
      NoNewPrivileges = true;
    };
  };
}
