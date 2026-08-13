{ ... }:

{
  virtualisation.podman.enable = true;

  virtualisation.oci-containers = {
    backend = "podman";
    containers.comet = {
      image = "docker.io/g0ldyy/comet:latest";
      ports = [ "127.0.0.1:8000:8000" ]; # public access via cloudflare tunnel, not the firewall
      volumes = [ "/var/lib/comet:/app/data" ];
      environment = {
        FASTAPI_HOST = "0.0.0.0";
        DATABASE_TYPE = "sqlite";
        DATABASE_PATH = "data/comet.db"; # relative to WORKDIR /app -> persisted volume
        SCRAPE_ZILEAN = "True";
        ZILEAN_URL = "https://zileanfortheweebs.midnightignite.me";
        # TODO: selfhost zilean in the future
      };
    };
  };

  systemd.tmpfiles.rules = [ "d /var/lib/comet 0750 root root -" ];
}
