{ inputs, lib, ... }:

{
  imports = [
    ./hardware.nix
    ./agent.nix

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
    authorizedKeysInHomedir = false;

    settings = {
      KexAlgorithms = [ "mlkem768x25519-sha256" ];
      HostKeyAlgorithms = "ssh-mldsa44-ed25519";
      PubkeyAcceptedAlgorithms = "ssh-mldsa44-ed25519";
      AuthenticationMethods = "publickey";
      PasswordAuthentication = false;
      KbdInteractiveAuthentication = false;
      PermitRootLogin = "no";
    };
  };

  users.users.adi.openssh.authorizedKeys.keyFiles = [ ./keys/adi-think.pub ];

  # DO NOT CHANGE
  system.stateVersion = "26.11";
}
