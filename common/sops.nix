{ config, lib, ... }:

{
  sops.defaultSopsFile = ../secrets/secrets.yaml;
  sops.age.keyFile = lib.mkDefault "/var/lib/sops-nix/key.txt";

  sops.secrets."github/ragtag-token" = {
    mode = "0400";
  };

  sops.templates."github-netrc" = {
    content = ''
      machine github.com
        login ${config.sops.placeholder."github/ragtag-token"}
        password x-oauth-basic
    '';
  };

  # Nix uses this to authenticate the private github:adithayyil/ragtag flake.
  nix.settings.netrc-file = config.sops.templates."github-netrc".path;
}
