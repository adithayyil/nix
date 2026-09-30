{ config, ... }:

{
  # both hosts fetch the private flake inputs
  sops.secrets."github/ragtag-token".sopsFile = ../secrets/shared.yaml;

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
