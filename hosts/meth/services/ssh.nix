{ ... }:

{
  services.openssh = {
    enable = true;
    # Use only the declarative key list; leave the old file for rollback.
    authorizedKeysInHomedir = false;

    settings = {
      KexAlgorithms = [ "mlkem768x25519-sha256" ];
      HostKeyAlgorithms = "ssh-mldsa44-ed25519";
      PubkeyAcceptedAlgorithms = "ssh-mldsa44-ed25519";
      AuthenticationMethods = "publickey";
      PasswordAuthentication = false;
      PermitRootLogin = "no";
      KbdInteractiveAuthentication = false;
      X11Forwarding = false;
      UseDns = false;
    };

    ports = [ 22 ];
  };

  users.users.adi.openssh.authorizedKeys.keyFiles = [ ../keys/adi-think.pub ];

  services.fail2ban = {
    enable = true;

    ignoreIP = [
      "127.0.0.1/8"
      "::1"
      "10.0.0.0/24"
    ];

    maxretry = 5;
    bantime = "1h";
  };

  programs.ssh.extraConfig = ''
    Host vel
      HostName max-velocity.uwaterloo.ca
      User athayyil
      IdentityFile ~/.ssh/vel
      IdentitiesOnly yes
  '';

  sops.secrets."ssh/vel" = {
    owner = "adi";
    path = "/home/adi/.ssh/vel";
  };
}
