{ pkgs, ... }:

{
  users.users.adi.extraGroups = [
    "plugdev"
    "input"
  ];
  users.groups.plugdev = { };

  services.udev.packages = [
    pkgs.stlink
    pkgs.probe-rs-tools
  ];
  services.udev.extraRules = ''
    SUBSYSTEM=="usb", ATTRS{idVendor}=="0925", ATTRS{idProduct}=="3881", MODE="0666"
  '';
}
