{
  config,
  lib,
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
        HostName = "10.0.0.76";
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
    };
  };
}
