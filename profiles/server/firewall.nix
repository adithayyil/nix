{ ... }:

{
  networking.firewall = {
    enable = true;

    allowedTCPPorts = [
      22
      80
      443
      3001
      8080
      1704 # snapcast streaming
      1705 # snapcast control
      1780 # snapcast http / snapweb
    ];

    logRefusedConnections = true;
  };
}
