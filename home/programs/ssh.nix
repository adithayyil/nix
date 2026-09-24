{
  config,
  pkgs,
  ...
}:

{
  programs.ssh = {
    enable = true;

    # Disable default config to avoid deprecation warning
    enableDefaultConfig = false;

    settings = {
      "meth" = {
        HostName = "ssh.mangoes.win";
        User = "adi";
        IdentityFile = "~/.ssh/meth";
        ProxyCommand = "${pkgs.cloudflared}/bin/cloudflared access ssh --hostname %h";
      };

      "meth.local" = {
        HostName = "meth.local";
        User = "adi";
        IdentityFile = "~/.ssh/meth";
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
