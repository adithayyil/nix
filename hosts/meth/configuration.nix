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
    ../../modules/base/private-inputs.nix

    inputs.sops-nix.nixosModules.sops

    ../../modules/services/ragtag.nix
  ];

  sops = {
    defaultSopsFile = ../../secrets/meth.yaml;
    age.keyFile = "/var/lib/sops-nix/key.txt";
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
