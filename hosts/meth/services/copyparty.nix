{
  config,
  inputs,
  pkgs,
  ...
}:

{
  imports = [ inputs.copyparty.nixosModules.default ];
  nixpkgs.overlays = [ inputs.copyparty.overlays.default ];

  sops.secrets."copyparty/adi".owner = "copyparty";

  services.copyparty = {
    enable = true;

    package = pkgs.copyparty.override {
      ffmpeg = pkgs.ffmpeg;
    };

    settings = {
      i = "127.0.0.1";
      p = 8080;
      shr = "/share";
      shr-adm = "adi";
      xff-hdr = "cf-connecting-ip";
      xff-src = "127.0.0.1,::1";
      rproxy = 1;
      e2ts = true; # Enable video transcoding
      e2d = true; # Enable thumbnail generation
    };

    accounts = {
      adi = {
        passwordFile = config.sops.secrets."copyparty/adi".path;
      };
    };

    volumes = {
      "/" = {
        path = "/srv/store";
        access = {
          rwd = [ "adi" ];
        };
      };
    };
  };

  systemd.tmpfiles.rules = [
    "d /srv/store 0755 copyparty copyparty -"
  ];
}
