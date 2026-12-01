{
  inputs,
  pkgs,
  ...
}:

{
  systemd.services.flipp-mcp = {
    description = "Flipp MCP remote server";
    wants = [ "network-online.target" ];
    after = [ "network-online.target" ];
    wantedBy = [ "multi-user.target" ];

    environment = {
      FLIPP_HOST = "127.0.0.1";
      FLIPP_PORT = "8081";
    };

    serviceConfig = {
      ExecStart = "${
        inputs.flipp-mcp.packages.${pkgs.stdenv.hostPlatform.system}.default
      }/bin/flipp-mcp-remote";
      DynamicUser = true;
      Restart = "always";
      RestartSec = 10;
    };
  };
}
