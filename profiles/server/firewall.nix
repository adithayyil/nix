{ config, lib, ... }:

let
  lanV4 = "10.0.0.0/8,172.16.0.0/12,192.168.0.0/16";
  lanV6 = "fe80::/10,fc00::/7";
in
{
  networking.firewall = {
    enable = true;

    allowedTCPPorts = [
      22
      80
      443
    ];

    # LAN only
    extraCommands = ''
      iptables -A nixos-fw -p tcp -s ${lanV4} -m multiport --dports 1704,1705,1780 -j nixos-fw-accept
    ''
    + lib.optionalString config.networking.enableIPv6 ''
      ip6tables -A nixos-fw -p tcp -s ${lanV6} -m multiport --dports 1704,1705,1780 -j nixos-fw-accept
    '';

    logRefusedConnections = true;
  };
}
