{
  pkgs,
  copyparty,
  sops-nix,
  comin,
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

    ../../profiles/server
    ../../common/sops.nix

    copyparty.nixosModules.default
    sops-nix.nixosModules.sops
    comin.nixosModules.comin
  ];

  nixpkgs.overlays = [ copyparty.overlays.default ];

  sops = {
    defaultSopsFile = ../../secrets/meth.yaml;
    age.keyFile = "/var/lib/sops-nix/key.txt";
  };

  services.watch-server = {
    enable = true;
    publish = true;
    enableTorBox = true;
  };

  services.ragtag = {
    enable = false;
    role = "both";
    # Copy or symlink a GGUF here and update the path.
    model = "/srv/ragtag/models/TinyLlama-1.1B-Chat-v1.0-Q4_K_M.gguf";
    totalLayers = 22;
    bytesPerLayer = 30000000;
    grpc = "0.0.0.0:50051";
    http = "0.0.0.0:3000";
    llamaPort = 18081;
    hostname = "meth";
    nodeId = "11111111-1111-1111-1111-111111111111";
    # Use a different ring port than think's reverse tunnel (50060).
    listen = "0.0.0.0:50061";
    openFirewall = true;
  };

  environment.systemPackages = with pkgs; [
    htop
    ncdu
  ];

  # DO NOT CHANGE
  system.stateVersion = "25.05";
}
