{ lib, sops-nix, ... }:

{
  imports = [
    ./hardware.nix

    ../../common/boot.nix
    ../../common/networking.nix
    ../../common/users.nix
    ../../common/nix.nix

    ../../profiles/server/avahi.nix
    ../../profiles/server/comin.nix
    ../../profiles/server/power.nix
    ../../profiles/server/sudo.nix

    sops-nix.nixosModules.sops
  ];

  fileSystems."/boot".options = lib.mkForce [ "umask=0077" ];

  sops.age.keyFile = "/var/lib/sops-nix/key.txt";

  services.comin.exporter.listen_address = "127.0.0.1";

  services.openssh = {
    enable = true;
    settings = {
      PasswordAuthentication = false;
      KbdInteractiveAuthentication = false;
      PermitRootLogin = "no";
    };
  };

  users.users.adi.openssh.authorizedKeys.keys = [
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAINVPpRyXNY6Xbg6oe4PTGDwn/7CO8CoA7pZe3YZkJ0Kc adi@think-for-palace"
  ];

  # DO NOT CHANGE
  system.stateVersion = "26.11";
}
