{
  config,
  lib,
  pkgs,
  ...
}:

let
  watch = config.services.watch-server;
  # Declarative Uptime Kuma monitors. Kuma has no NixOS options for these
  # (its state is only in kuma.db), so a oneshot reconciles them into the DB.
  # type "http" -> url (+ optional method/headers/body); type "port" -> hostname + port.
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
    (
      if watch.publish then
        {
          name = "watch-server";
          type = "http";
          url = "http://127.0.0.1:${toString watch.port}/healthz";
        }
      else
        {
          name = "aiostreams";
          type = "port";
          hostname = "127.0.0.1";
          port = watch.tunnelPort;
        }
    )
    {
      # MCP Streamable HTTP: a plain GET is 406 by protocol, so probe with a
      # JSON-RPC initialize POST (200).
      name = "flipp-mcp";
      type = "http";
      url = "https://flipp.adithayyil.com/mcp";
      method = "POST";
      headers = ''{"Accept":"application/json, text/event-stream","Content-Type":"application/json"}'';
      body = ''{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"uptime-kuma","version":"1"}}}'';
    }
    {
      name = "status";
      type = "http";
      url = "https://status.mangoes.win";
    }
    {
      name = "hermes";
      type = "http";
      url = "http://127.0.0.1:9119/api/health";
    }
    {
      name = "ssh";
      type = "port";
      hostname = "127.0.0.1";
      port = 22;
    }
    {
      name = "signal";
      type = "port";
      hostname = "127.0.0.1";
      port = 8280;
    }
  ];

  sqlStr = v: "'" + lib.replaceStrings [ "'" ] [ "''" ] (toString v) + "'";
  lit =
    v:
    if v == null then
      "NULL"
    else if lib.isInt v then
      toString v
    else
      sqlStr (toString v);

  fieldsFor = m: {
    type = m.type;
    url = m.url or null;
    hostname = m.hostname or null;
    port = m.port or null;
    method = m.method or "GET";
    headers = m.headers or null;
    body = m.body or null;
    accepted_statuscodes_json = m.acceptedStatusCodes or ''["200-299"]'';
    interval = m.interval or 60;
    maxretries = m.maxretries or 0;
    retry_interval = m.retryInterval or 60;
    active = 1;
    weight = 2000;
    user_id = 1;
  };

  cols = [
    "type"
    "url"
    "hostname"
    "port"
    "method"
    "headers"
    "body"
    "accepted_statuscodes_json"
    "interval"
    "maxretries"
    "retry_interval"
    "active"
    "weight"
    "user_id"
  ];

  monitorStmt =
    m:
    let
      f = fieldsFor m;
      vals = map (c: lit f.${c}) cols;
      guard = lib.concatMapStringsSep " OR " (c: "(${c} IS NOT ${lit f.${c}})") cols;
      sets = lib.concatMapStringsSep ", " (c: "${c} = ${lit f.${c}}") cols;
    in
    ''
      INSERT INTO monitor (name, ${lib.concatStringsSep ", " cols})
      SELECT ${lit m.name}, ${lib.concatStringsSep ", " vals}
      WHERE NOT EXISTS (SELECT 1 FROM monitor WHERE name = ${sqlStr m.name});
      UPDATE monitor SET ${sets}
      WHERE name = ${sqlStr m.name} AND (${guard});
    '';

  seedFile = pkgs.writeText "kuma-monitors.sql" ''
    PRAGMA busy_timeout=5000;
    ${lib.concatMapStrings monitorStmt monitors}
    UPDATE monitor SET active = 0 WHERE active = 1 AND (
      (name = 'watch script' AND url = 'https://watch.mangoes.win') OR
      (name = 'snapcast' AND hostname = '127.0.0.1' AND port = 1704)
    );
    ${lib.optionalString watch.publish ''
      UPDATE monitor SET active = 0
      WHERE active = 1 AND name = 'aiostreams' AND hostname = '127.0.0.1' AND port = ${toString watch.tunnelPort};
    ''}
    SELECT total_changes();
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

      changed=$(sqlite3 "$db" < ${seedFile} | tail -n1)
      if [ "$changed" != "0" ]; then
        echo "reconciled monitors ($changed row(s) changed); restarting uptime-kuma"
        systemctl restart uptime-kuma.service
      fi
    '';
  };
}
