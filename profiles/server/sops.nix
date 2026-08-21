{ ... }:

{
  sops = {
    secrets = {
      "copyparty/adi" = {
        owner = "copyparty";
        mode = "0400";
      };

      "cloudflared/credentials" = {
        mode = "0400";
      };

      "codeberg/status-token" = {
        mode = "0400";
      };

      # Bearer token for dense-server. Stays root-owned: the unit picks it up
      # through LoadCredential, which systemd resolves before dropping privileges.
      "dense/token".mode = "0400";
    };
  };
}
