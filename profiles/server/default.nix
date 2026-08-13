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
    ../../common/comet.nix
    ./avahi.nix
    ./comin.nix
    ./uptime-kuma.nix
  ];
}
