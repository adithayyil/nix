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
    };
  };
}
