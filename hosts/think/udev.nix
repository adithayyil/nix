{ pkgs, ... }:

{
  users.users.adi.extraGroups = [
    "plugdev"
    "input"
    "uinput"
  ];
  users.groups.plugdev = { };

  # For Handy's evdev backend (grabs keyboards, re-injects via /dev/uinput).
  hardware.uinput.enable = true;

  services.udev.packages = [
    pkgs.stlink
    pkgs.probe-rs-tools
  ];
  services.udev.extraRules = ''
    SUBSYSTEM=="usb", ATTRS{idVendor}=="0925", ATTRS{idProduct}=="3881", GROUP="plugdev", MODE="0660"
  '';
}
