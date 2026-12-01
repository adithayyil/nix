{ ... }:

{
  # advertise this host over mDNS (<hostname>.local) so LAN clients can reach it without a fixed IP
  services.avahi = {
    enable = true;
    publish = {
      enable = true;
      addresses = true;
    };
  };
}
