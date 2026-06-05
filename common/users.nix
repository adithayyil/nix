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

  services.udev.extraRules = ''
    SUBSYSTEM=="usb", ATTRS{idVendor}=="0925", ATTRS{idProduct}=="3881", MODE="0666"
  '';
}
