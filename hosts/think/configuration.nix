{
  config,
  pkgs,
  lib,
  sops-nix,
  ...
}:

{
  imports = [
    ./hardware.nix

    ../../common/boot.nix
    ../../common/networking.nix
    ../../common/users.nix
    ../../common/fonts.nix
    ../../common/nix.nix
    ../../common/sops.nix

    ../../profiles/desktop

    ../../programs/firefox.nix
    ../../programs/steam.nix

    sops-nix.nixosModules.sops
  ];

  # think's age key is at the user path instead of /var/lib/sops-nix/key.txt.
  sops.age.keyFile = lib.mkForce "/home/adi/.config/sops/age/keys.txt";

  networking.networkmanager.enable = true;

  services.ragtag = {
    enable = false;
    role = "node";
    # mDNS discovery is preferred on the LAN; these are tunnel fallbacks.
    coordinator = "127.0.0.1:50051";
    rpcAddr = "127.0.0.1:50053";
    hostname = "think";
    nodeId = "22222222-2222-2222-2222-222222222222";
    openFirewall = true;
    tunnel = {
      enable = true;
      coordinatorSsh = "meth";
      localGrpc = 50051;
      localHttp = 3000;
      reverseRpc = 50053;
      reverseRing = 50060;
    };
  };

  environment.systemPackages = with pkgs; [
    sops
    proton-vpn
  ];

  networking.firewall = {
    # for localsend
    allowedTCPPorts = [ 53317 ];
    allowedUDPPorts = [ 53317 ];
  };

  # DO NOT CHANGE
  system.stateVersion = "25.05";
}
