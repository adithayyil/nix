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
}
