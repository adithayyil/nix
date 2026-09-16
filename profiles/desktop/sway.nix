{ pkgs, ... }:

{
  programs.sway = {
    enable = true;
    wrapperFeatures.gtk = true;
    extraPackages = [ ];
  };

  # xdg-desktop-portal-wlr's screencast output picker (chooser_type=auto tries
  # wmenu/wofi/bemenu/mew/fuzzel) needs one of them on the *portal service's*
  # PATH — the service PATH is a fixed NixOS drop-in, so fuzzel installed via
  # home-manager or systemPackages is never seen. Setting `path` here puts
  # fuzzel on it (rendered ahead of the default coreutils/findutils/... PATH).
  systemd.user.services.xdg-desktop-portal-wlr.path = [ pkgs.fuzzel ];

  xdg.portal = {
    enable = true;
    wlr.enable = true;
  };
}
