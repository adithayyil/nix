{
  config,
  pkgs,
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
  ];

  # Static IP on ethernet link to meth
  networking.interfaces.eno1 = {
    ipv4.addresses = [
      {
        address = "10.0.0.2";
        prefixLength = 24;
      }
    ];
  };

  networking.defaultGateway = {
    address = "10.0.0.1";
    interface = "eno1";
  };

  networking.nameservers = [
    "1.1.1.1"
    "1.0.0.1"
  ];

  environment.systemPackages = with pkgs; [
    htop
  ];

  # DO NOT CHANGE
  system.stateVersion = "25.05";
}
