{
  config,
  pkgs,
  dense,
  ...
}:

{
  imports = [ dense.nixosModules.default ];

  services.dense-server = {
    enable = true;
    host = "127.0.0.1";
    port = 8090;
    dataDir = "/srv/dense";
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
      [ -e big.bin ] || ${
        dense.packages.${pkgs.stdenv.hostPlatform.system}.dense
      }/bin/dense-server gen big.bin 2G
      [ -e small.bin ] || ${
        dense.packages.${pkgs.stdenv.hostPlatform.system}.dense
      }/bin/dense-server gen small.bin 4M
    '';

    serviceConfig = {
      Type = "oneshot";
      User = "dense";
      Group = "dense";
      RemainAfterExit = true;
    };
  };
}
