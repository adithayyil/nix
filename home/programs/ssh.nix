{
  pkgs,
  ...
}:

let
  hybrid = {
    User = "adi";
    IdentitiesOnly = "yes";
    KexAlgorithms = "mlkem768x25519-sha256";
    HostKeyAlgorithms = "ssh-mldsa44-ed25519";
    PubkeyAcceptedAlgorithms = "ssh-mldsa44-ed25519";
    StrictHostKeyChecking = "yes";
  };
  meth = hybrid // {
    IdentityFile = "~/.ssh/meth";
  };
in
{
  programs.ssh = {
    enable = true;

    # Disable default config to avoid deprecation warning
    enableDefaultConfig = false;

    settings = {
      "meth" = meth // {
        HostName = "ssh.mangoes.win";
        ProxyCommand = "${pkgs.cloudflared}/bin/cloudflared access ssh --hostname %h";
      };

      "meth.local" = meth;

      "deck" = {
        HostName = "10.0.0.151";
        User = "adi";
        IdentityFile = "~/.ssh/steamdeck";
        IdentitiesOnly = "yes";
      };

      "palace palace.local" = hybrid // {
        HostName = "palace.local";
        IdentityFile = "~/.ssh/palace";
      };

      "github.com" = {
        IdentityFile = "~/.ssh/github";
      };

      "codeberg.org" = {
        IdentityFile = "~/.ssh/git";
      };

      "git.uwaterloo.ca" = {
        IdentityFile = "~/.ssh/git";
        IdentitiesOnly = "yes";
      };

      "vel" = {
        HostName = "max-velocity.uwaterloo.ca";
        User = "athayyil";
        IdentityFile = "~/.ssh/vel";
        IdentitiesOnly = "yes";
      };
    };
  };
}
