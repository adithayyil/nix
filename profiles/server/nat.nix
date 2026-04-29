{
  config,
  lib,
  pkgs,
  ...
}:

{
  # Static IP on ethernet for direct link to Compaq
  networking.interfaces.enp1s0 = {
    ipv4.addresses = [
      {
        address = "10.0.0.1";
        prefixLength = 24;
      }
    ];
  };

  # Don't let NetworkManager touch the ethernet interface
  networking.networkmanager.unmanaged = [ "enp1s0" ];

  # NAT: masquerade traffic from ethernet out through WiFi
  networking.nat = {
    enable = true;
    internalInterfaces = [ "enp1s0" ];
    externalInterface = "wlp2s0";
  };
}
