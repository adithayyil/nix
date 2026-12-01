{ inputs, pkgs, ... }:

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

    inputs.sops-nix.nixosModules.sops
  ];

  nix.settings.trusted-users = [ "adi" ];

  sops = {
    defaultSopsFile = ../../secrets/think.yaml;
    age.keyFile = "/home/adi/.config/sops/age/keys.txt";
  };

  environment.systemPackages = [ pkgs.sops ];

  networking.firewall = {
    # for localsend
    allowedTCPPorts = [ 53317 ];
    allowedUDPPorts = [ 53317 ];
  };

  # DO NOT CHANGE
  system.stateVersion = "25.05";
}
