{
  config,
  lib,
  pkgs,
  ...
}:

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
