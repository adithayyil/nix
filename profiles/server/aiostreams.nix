{ config, lib, ... }:

let
  stateDir = "/var/lib/aiostreams";
in
lib.mkIf (!config.services.watch-server.publish) {
  sops.secrets."aiostreams/env" = {
    sopsFile = ../../secrets/aiostreams.yaml;
    restartUnits = [ "podman-aiostreams.service" ];
  };

  virtualisation.oci-containers.containers.aiostreams = {
    image = "ghcr.io/viren070/aiostreams:v2.38.1@sha256:1b90bc2fda70f365dff2ce98fc311a24708cca9841efe09aefe309cd4da1fb2c";
    ports = [ "127.0.0.1:3000:3000" ];
    volumes = [ "${stateDir}:/app/data" ];
    environment = {
      BASE_URL = "https://watch.mangoes.win";
      DATABASE_URI = "sqlite://./data/db.sqlite";
      AIOSTREAMS_AUTH_REQUIRED = "true";
      ALLOW_PRIVATE_URLS = "false";
      JELLYFIN_PIN_SIGN_IN = "true";
    };
    environmentFiles = [ config.sops.secrets."aiostreams/env".path ];
  };

  systemd.services.podman-aiostreams.after = [ "systemd-tmpfiles-setup.service" ];
  systemd.tmpfiles.rules = [ "d ${stateDir} 0750 root root -" ];
}
