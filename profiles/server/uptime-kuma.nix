{ lib, pkgs, ... }:

let
  # Declarative Uptime Kuma monitors. Kuma has no NixOS options for these
  # (its state is only in kuma.db), so a oneshot reconciles them into the DB.
  # type "http" -> url; type "port" -> hostname + port.
  monitors = [
    {
      name = "store";
      type = "http";
      url = "https://store.mangoes.win";
    }
    {
      name = "vault";
      type = "http";
      url = "https://vault.mangoes.win";
    }
    {
      name = "stream (comet)";
      type = "http";
      url = "https://stream.mangoes.win";
    }
    {
      name = "watch script";
      type = "http";
      url = "https://watch.mangoes.win";
    }
    {
      name = "flipp-mcp";
      type = "http";
      url = "https://flipp.adithayyil.com/mcp";
    }
    {
      name = "status";
      type = "http";
      url = "https://status.mangoes.win";
    }
    {
      name = "ssh";
      type = "port";
      hostname = "127.0.0.1";
      port = 22;
    }
    {
      name = "snapcast";
      type = "port";
      hostname = "127.0.0.1";
      port = 1704;
    }
  ];

  sqlStr = v: "'" + lib.replaceStrings [ "'" ] [ "''" ] (toString v) + "'";

  monitorStmt =
    m:
    let
      http = m.type == "http";
      cols = [ "name" "type" ]
        ++ (if http then [ "url" ] else [ "hostname" "port" ])
        ++ [
          "user_id"
          "interval"
          "maxretries"
          "retry_interval"
          "active"
          "weight"
          "accepted_statuscodes_json"
          "method"
        ];
      vals = [
        (sqlStr m.name)
        (sqlStr m.type)
      ]
      ++ (if http then [ (sqlStr m.url) ] else [ (sqlStr m.hostname) (toString m.port) ])
      ++ [
        "1"
        "60"
        "0"
        "60"
        "1"
        "2000"
        (sqlStr ''["200-299"]'')
        (sqlStr "GET")
      ];
    in
    ''
      INSERT INTO monitor (${lib.concatStringsSep ", " cols})
      SELECT ${lib.concatStringsSep ", " vals}
      WHERE NOT EXISTS (SELECT 1 FROM monitor WHERE name = ${sqlStr m.name});
    '';

  seedFile = pkgs.writeText "kuma-monitors.sql" ''
    PRAGMA busy_timeout=5000;
    ${lib.concatMapStrings monitorStmt monitors}
  '';
in
{
  services.uptime-kuma = {
    enable = true;
    settings = {
      HOST = "127.0.0.1";
      PORT = "3001";
    };
  };

  systemd.services.uptime-kuma-monitors = {
    description = "Reconcile declarative Uptime Kuma monitors";
    after = [ "uptime-kuma.service" ];
    wants = [ "uptime-kuma.service" ];
    wantedBy = [ "multi-user.target" ];
    path = [
      pkgs.sqlite
      pkgs.curl
      pkgs.systemd
      pkgs.coreutils
    ];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
    };
    script = ''
      set -euo pipefail
      db=/var/lib/uptime-kuma/kuma.db

      # wait for Kuma to finish its DB migration and start serving
      for _ in $(seq 1 90); do
        curl -fsS -o /dev/null http://127.0.0.1:3001/ && break
        sleep 2
      done

      before=$(sqlite3 "$db" 'select count(*) from monitor;')
      sqlite3 "$db" < ${seedFile}
      after=$(sqlite3 "$db" 'select count(*) from monitor;')

      if [ "$before" != "$after" ]; then
        echo "inserted $((after - before)) monitor(s); restarting uptime-kuma"
        systemctl restart uptime-kuma.service
      fi
    '';
  };
}
