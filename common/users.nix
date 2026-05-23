{
  config,
  lib,
  pkgs,
  ...
}:

{
  users.users.adi = {
    isNormalUser = true;
    extraGroups = [
      "wheel"
      "networkmanager"
      "input"
      "plugdev"
    ];
    packages = with pkgs; [
    ];
  };

  users.groups.plugdev = { };

  services.udev.packages = [ pkgs.stlink ];
}
