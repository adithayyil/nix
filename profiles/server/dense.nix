{
  config,
  lib,
  pkgs,
  dense,
  ...
}:

let
  densePkg = dense.packages.${pkgs.stdenv.hostPlatform.system}.dense;
in
{
  imports = [ dense.nixosModules.default ];

  sops.secrets."dense/token" = { };

  services.dense-server = {
    enable = true;
    host = "127.0.0.1";
    port = 8090;
    dataDir = "/srv/dense";
    # root-owned, read via LoadCredential before privileges drop
    tokenFile = config.sops.secrets."dense/token".path;
  };

  # Test material for the FUSE client: large enough that fetching whole files
  # would be obviously wrong, generated in place rather than committed.
  systemd.services.dense-server-testdata = {
    description = "Generate dense test files";
    wantedBy = [ "multi-user.target" ];
    after = [ "dense-server.service" ];

    script = ''
      cd /srv/dense
      [ -e big.bin ] || ${lib.getExe' densePkg "dense-server"} gen big.bin 2G
      [ -e small.bin ] || ${lib.getExe' densePkg "dense-server"} gen small.bin 4M
    '';

    serviceConfig = {
      Type = "oneshot";
      User = "dense";
      Group = "dense";
      RemainAfterExit = true;
    };
  };
}
