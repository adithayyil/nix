{
  inputs,
  pkgs,
  ...
}:

{
  imports = [
    ./hardware.nix
    ./wifi-recovery.nix

    ../../modules/base/boot.nix
    ../../modules/base/networking.nix
    ../../modules/base/users.nix
    ../../modules/base/fonts.nix
    ../../modules/base/nix.nix

    ./services

    inputs.sops-nix.nixosModules.sops
  ];

  sops = {
    defaultSopsFile = ../../secrets/meth.yaml;
    age = {
      keyFile = "/var/lib/sops-nix/key-pq.txt";
      sshKeyPaths = [ ];
    };
    gnupg.sshKeyPaths = [ ];
  };

  environment.systemPackages = with pkgs; [
    htop
    ncdu
  ];

  # DO NOT CHANGE
  system.stateVersion = "25.05";
}
