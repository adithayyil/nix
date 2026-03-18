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
    ];
    packages = with pkgs; [
    ];
  };
}
