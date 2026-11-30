{
  proton-vpn,
  python3Packages,
  coreutils,
  wireguard-tools,
  lib,
  writeText,
  allowedUser,
}:
let
  busName = "me.proton.vpn.split_tunneling";
  # The daemon accepts a UID in its D-Bus methods. Don't give every local user access.
  dbusPolicy = writeText "proton-vpn-split-tunneling.conf" ''
    <!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
      "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
    <busconfig>
      <policy user="root">
        <allow own="${busName}"/>
        <allow send_destination="${busName}"/>
      </policy>
      <policy user="${lib.escapeXML allowedUser}">
        <allow send_destination="${busName}"/>
      </policy>
    </busconfig>
  '';

  # Backport the service packaging to the daemon in our pinned Nixpkgs.
  daemon = python3Packages.proton-vpn-daemon.overridePythonAttrs (old: {
    postPatch = (old.postPatch or "") + ''
      substituteInPlace setup.py \
        --replace-fail 'entry_points={' \
        'entry_points={"console_scripts": ["proton-vpn-daemon = proton.vpn.daemon.__main__:run_forever"],'
      substituteInPlace proton/vpn/daemon/split_tunneling/apps/socket_monitor.py \
        --replace-fail /usr/bin/wg ${lib.getExe' wireguard-tools "wg"}
    '';

    postInstall = (old.postInstall or "") + ''
      install -Dm444 ${dbusPolicy} "$out/share/dbus-1/system.d/${busName}.conf"
      mkdir -p "$out/share/dbus-1/system-services" "$out/lib/systemd/system"
      substitute rpmbuild/SOURCES/dbus.service "$out/share/dbus-1/system-services/${busName}.service" \
        --replace-fail /bin/false ${coreutils}/bin/false \
        --replace-fail SystemdService=proton.VPN.service SystemdService=${busName}.service
      substitute rpmbuild/SOURCES/systemd.service "$out/lib/systemd/system/${busName}.service" \
        --replace-fail '/usr/bin/python3 -m proton.vpn.daemon' "$out/bin/proton-vpn-daemon"
    '';
  });
in
proton-vpn.overridePythonAttrs (old: {
  dependencies = old.dependencies ++ [ daemon ];
  passthru = (old.passthru or { }) // {
    inherit daemon busName;
  };
})
