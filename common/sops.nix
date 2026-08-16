{ config, lib, ... }:

{
  sops.defaultSopsFile = ../secrets/secrets.yaml;
  sops.age.keyFile = lib.mkDefault "/var/lib/sops-nix/key.txt";

  sops.secrets."github/ragtag-token" = {
    mode = "0400";
  };

  sops.templates."access-tokens" = {
    path = "/etc/nix/access-tokens.conf";
    mode = "0440";
    group = "wheel";
    content = ''
      access-tokens = github.com=${config.sops.placeholder."github/ragtag-token"}
    '';
  };

  nix.extraOptions = ''
    !include /etc/nix/access-tokens.conf
  '';
}
