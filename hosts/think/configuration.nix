{ pkgs, ... }:

{
  imports = [
    ./hardware.nix
    ./proton-vpn.nix

    ../../modules/base/boot.nix
    ../../modules/base/networking.nix
    ../../modules/base/users.nix
    ../../modules/base/fonts.nix
    ../../modules/base/nix.nix

    ../../modules/desktop/sway.nix
    ../../modules/desktop/greetd.nix
    ./graphics.nix
    ./power.nix
    ./services.nix
    ./udev.nix

    ../../modules/services/comet.nix

    ../../modules/desktop/firefox.nix
    ../../modules/desktop/steam.nix
  ];

  nix.settings.trusted-users = [ "adi" ];

  environment.systemPackages = [ pkgs.sops ];
  programs.ssh.startAgent = true;

  networking.firewall = {
    # for localsend
    allowedTCPPorts = [ 53317 ];
    allowedUDPPorts = [ 53317 ];
  };

  # DO NOT CHANGE
  system.stateVersion = "25.05";
}
