{ pkgs, space, ... }:

{
  imports = [ space.nixosModules.default ];

  services.space-server = {
    enable = true;
    host = "127.0.0.1";
    port = 8090;
    dataDir = "/srv/space";
  };

  # Test material for the FUSE client: large enough that fetching whole files
  # would be obviously wrong, generated in place rather than committed.
  systemd.services.space-server-testdata = {
    description = "Generate space test files";
    wantedBy = [ "multi-user.target" ];
    after = [ "space-server.service" ];

    script = ''
      cd /srv/space
      [ -e big.bin ] || ${
        space.packages.${pkgs.stdenv.hostPlatform.system}.space
      }/bin/space-server gen big.bin 2G
      [ -e small.bin ] || ${
        space.packages.${pkgs.stdenv.hostPlatform.system}.space
      }/bin/space-server gen small.bin 4M
    '';

    serviceConfig = {
      Type = "oneshot";
      User = "space";
      Group = "space";
      RemainAfterExit = true;
    };
  };
}
