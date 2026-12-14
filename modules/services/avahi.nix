{
  # Advertise this host as <hostname>.local on the LAN.
  services.avahi = {
    enable = true;
    settings.publish = {
      disable-publishing = false;
      publish-addresses = true;
    };
  };
}
