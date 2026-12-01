{
  config,
  inputs,
  pkgs,
  ...
}:

let
  protonVpn = pkgs.callPackage ../../pkgs/proton-vpn { allowedUser = "adi"; };
  kernel = config.boot.kernelPackages.kernel;
  kernelModuleDir = "${kernel.dev}/lib/modules/${kernel.modDirVersion}";
  # BCC needs both the generated headers and the kernel source headers.
  kernelHeaders = pkgs.symlinkJoin {
    name = "proton-vpn-kernel-headers-${kernel.modDirVersion}";
    paths = [
      "${kernelModuleDir}/build"
      "${kernelModuleDir}/source"
    ];
  };
in
{
  imports = [
    ./hardware.nix

    ../../modules/base/boot.nix
    ../../modules/base/networking.nix
    ../../modules/base/users.nix
    ../../modules/base/fonts.nix
    ../../modules/base/nix.nix
    ../../modules/base/private-inputs.nix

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

    ../../modules/services/ragtag.nix
  ];

  nix.settings.trusted-users = [ "adi" ];

  sops = {
    defaultSopsFile = ../../secrets/think.yaml;
    age.keyFile = "/home/adi/.config/sops/age/keys.txt";
  };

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

  environment.systemPackages = [
    pkgs.sops
    protonVpn
  ];

  services.dbus.packages = [ protonVpn.daemon ];
  systemd.packages = [ protonVpn.daemon ];
  systemd.services.${protonVpn.busName} = {
    wantedBy = [ "multi-user.target" ];
    path = [ pkgs.kmod ];
    environment.BCC_KERNEL_SOURCE = "${kernelHeaders}";
  };

  networking.firewall = {
    # for localsend
    allowedTCPPorts = [ 53317 ];
    allowedUDPPorts = [ 53317 ];
  };

  # DO NOT CHANGE
  system.stateVersion = "25.05";
}
