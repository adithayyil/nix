{
  imports = [
    ./ssh.nix
    ./firewall.nix
    ./power.nix
    ./sudo.nix
    ./sops.nix
    ./vaultwarden.nix
    ./caddy.nix
    ./copyparty.nix
    ./cloudflared.nix
    ./flipp-mcp.nix
    ../../common/comet.nix
    ./avahi.nix
    ./comin.nix
    ./uptime-kuma.nix
  ];
}
