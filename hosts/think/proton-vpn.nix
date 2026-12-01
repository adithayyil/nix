{ config, pkgs, ... }:

let
  daemon = pkgs.python3Packages.proton-vpn-daemon;
  busName = "me.proton.vpn.split_tunneling";

  # The daemon accepts a UID in its methods, so limit who can call it.
  dbusPolicy = pkgs.writeText "proton-vpn-split-tunneling.conf" ''
    <!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
      "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
    <busconfig>
      <policy user="root">
        <allow own="${busName}"/>
        <allow send_destination="${busName}"/>
      </policy>
      <policy user="adi">
        <allow send_destination="${busName}"/>
      </policy>
    </busconfig>
  '';

  inherit (config.boot.kernelPackages) kernel;
  kernelModuleDir = "${kernel.dev}/lib/modules/${kernel.modDirVersion}";
  # BCC needs both the generated headers and the kernel source headers.
  kernelHeaders = pkgs.symlinkJoin {
    name = "proton-vpn-kernel-headers-${kernel.modDirVersion}";
    paths = [
      "${kernelModuleDir}/build"
      "${kernelModuleDir}/source"
    ];
  };
in
{
  environment.systemPackages = [ (pkgs.proton-vpn.override { withSplitTunneling = true; }) ];

  # Use upstream D-Bus activation without installing its default policy.
  services.dbus.packages = [
    (pkgs.linkFarm "proton-vpn-dbus" {
      "share/dbus-1/system.d/${busName}.conf" = dbusPolicy;
      "share/dbus-1/system-services/${busName}.service" =
        "${daemon}/share/dbus-1/system-services/${busName}.service";
    })
  ];

  systemd.packages = [ daemon ];
  systemd.services.${busName} = {
    wantedBy = [ "multi-user.target" ];
    path = [ pkgs.kmod ];
    environment.BCC_KERNEL_SOURCE = "${kernelHeaders}";
  };
}
