{
  config,
  lib,
  ...
}:

let
  lanV4 = "10.0.0.0/8,172.16.0.0/12,192.168.0.0/16";
  lanV6 = "fe80::/10,fc00::/7";
in
{
  services.pipewire = {
    enable = true;
    pulse.enable = true;
  };

  services.logind.settings.Login = {
    HandleLidSwitch = "suspend";
    HandleLidSwitchExternalPower = "suspend";
    HandleLidSwitchDocked = "suspend";
  };

  services.xserver.enable = false;

  programs.thunar.enable = true;
  services.gvfs.enable = true;
  services.udisks2.enable = true;

  services.printing.enable = true;

  services.avahi = {
    enable = true;
    nssmdns4 = true;
    openFirewall = true;
  };

  # spacefs-fused needs the setuid fusermount helpers.
  programs.fuse.enable = true;

  services.syncthing = {
    enable = true;
    user = "adi";
    dataDir = "/home/adi";
    openDefaultPorts = false;
    settings.folders = {
      music = {
        path = "/home/adi/music";
      };
    };
  };

  # LAN only
  networking.firewall.extraCommands = ''
    iptables -A nixos-fw -p tcp -s ${lanV4} -m multiport --dports 22000 -j nixos-fw-accept
    iptables -A nixos-fw -p udp -s ${lanV4} -m multiport --dports 22000,21027 -j nixos-fw-accept
  ''
  + lib.optionalString config.networking.enableIPv6 ''
    ip6tables -A nixos-fw -p tcp -s ${lanV6} -m multiport --dports 22000 -j nixos-fw-accept
    ip6tables -A nixos-fw -p udp -s ${lanV6} -m multiport --dports 22000,21027 -j nixos-fw-accept
  '';
}
