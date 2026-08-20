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

  networking.networkmanager.enable = true;

  services.ragtag = {
    enable = true;
    role = "both";
    # Dense 40B Q4_K_M target that exceeds think's single-node RAM but fits
    # the pooled total. Total layers and bytes-per-layer are read from the
    # GGUF file at coordinator startup, so the old manual overrides are
    # intentionally omitted.
    # NOTE: do not push/switch until /srv/ragtag/models/gemma-3-40b.Q4_K_M.gguf
    # is fully downloaded and /srv/ragtag/models/google_gemma-3-1b-it-Q4_K_M.gguf
    # exists.
    model = "/srv/ragtag/models/gemma-3-40b.Q4_K_M.gguf";
    specDraftModel = "/srv/ragtag/models/google_gemma-3-1b-it-Q4_K_M.gguf";
    specDraftNMax = 3;
    specType = "draft-simple";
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

  nix.settings.trusted-users = [
    "adi"
    "root"
  ];

  # DO NOT CHANGE
  system.stateVersion = "25.05";
}
