{
  config,
  lib,
  pkgs,
  ...
}:

{
  sops = {
    defaultSopsFile = ../../secrets/secrets.yaml;
    age.keyFile = "/var/lib/sops-nix/key.txt";

    secrets = {
      "copyparty/adi" = {
        owner = "copyparty";
        mode = "0400";
      };

      "cloudflared/credentials" = {
        mode = "0400";
      };

      # codeberg api token (commit-status write) — comin reports deploy status
      "codeberg/status-token" = {
        mode = "0400";
      };
    };
  };
}
