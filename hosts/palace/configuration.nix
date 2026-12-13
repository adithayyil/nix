{ inputs, lib, ... }:

{
  imports = [
    ./hardware.nix

    ../../modules/base/boot.nix
    ../../modules/base/networking.nix
    ../../modules/base/users.nix
    ../../modules/base/nix.nix

    ../../modules/services/avahi.nix
    ../../modules/services/comin.nix
    ../../modules/base/always-on.nix
    ../../modules/base/passwordless-sudo.nix

    inputs.sops-nix.nixosModules.sops
  ];

  fileSystems."/boot".options = lib.mkForce [ "umask=0077" ];

  sops = {
    age = {
      keyFile = "/var/lib/sops-nix/key-pq.txt";
      sshKeyPaths = [ ];
    };
    gnupg.sshKeyPaths = [ ];
  };

  services.comin.exporter.listen_address = "127.0.0.1";

  services.openssh = {
    enable = true;
    settings = {
      PasswordAuthentication = false;
      KbdInteractiveAuthentication = false;
      PermitRootLogin = "no";
    };
  };

  users.users.adi.openssh.authorizedKeys = {
    keyFiles = [ ./keys/adi-think.pub ];
    keys = [
      "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAINVPpRyXNY6Xbg6oe4PTGDwn/7CO8CoA7pZe3YZkJ0Kc adi@think-for-palace"
    ];
  };

  # DO NOT CHANGE
  system.stateVersion = "26.11";
}
