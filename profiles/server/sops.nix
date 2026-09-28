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

      # Dotenv for the hermes gateway (OPENCODE_GO_API_KEY). Activation appends
      # it to $HERMES_HOME/.env, so the service user never reads the secret file.
      "hermes/env".mode = "0400";

      "ssh/vel" = {
        owner = "adi";
        mode = "0400";
        path = "/home/adi/.ssh/vel";
      };
    };
  };
}
