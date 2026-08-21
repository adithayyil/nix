{ ... }:

{
  services.pipewire = {
    enable = true;
    pulse.enable = true;
  };

  services.logind.settings.Login = {
    HandleLidSwitch = "suspend";
    HandleLidSwitchExternalPower = "suspend";
    HandleLidSwitchDocked = "suspend";
  };

  services.xserver.enable = false;

  services.udisks2.enable = true;

  services.printing.enable = true;

  services.avahi = {
    enable = true;
    nssmdns4 = true;
    openFirewall = true;
  };

  # spacefs-fused needs the setuid fusermount helpers.
  programs.fuse.enable = true;

  services.syncthing = {
    enable = true;
    user = "adi";
    dataDir = "/home/adi";
    openDefaultPorts = true;
    settings.folders = {
      music = {
        path = "/home/adi/music";
      };
    };
  };
}
