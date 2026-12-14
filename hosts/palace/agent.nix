{ inputs, pkgs, ... }:

let
  user = "agent";
  home = "/home/${user}";
  herdrConfig = (pkgs.formats.toml { }).generate "herdr-agent.toml" {
    onboarding = false;
    terminal.shell_mode = "login";
    update = {
      version_check = false;
      manifest_check = false;
    };
    experimental.pane_history = false;
  };
  piHook = "${pkgs.herdr}/share/herdr/integrations/pi/herdr-agent-state.ts";
in
{
  imports = [ inputs.home-manager.nixosModules.home-manager ];

  users.groups.${user} = { };
  users.users.${user} = {
    isNormalUser = true;
    group = user;
    inherit home;
    linger = true;
    openssh.authorizedKeys.keyFiles = [ ./keys/adi-think.pub ];
  };

  home-manager = {
    useGlobalPkgs = true;
    useUserPackages = true;
    backupFileExtension = "pre-home-manager";

    users.${user} = {
      imports = [
        inputs.nvf.homeModules.default
        ../../home/programs/neovim.nix
        ../../home/programs/pi.nix
      ];

      home.stateVersion = "26.11";
      home.packages = with pkgs; [
        claude-code
        herdr
        git
        nodejs
      ];
    };
  };

  # Herdr connects using non-interactive SSH commands. Give those commands the
  # per-user package profile without depending on a shell startup file.
  services.openssh.extraConfig = ''
    Match User ${user}
      AuthorizedKeysFile /etc/ssh/authorized_keys.d/%u
      PubkeyAcceptedAlgorithms ssh-mldsa44-ed25519
      DisableForwarding yes
      PermitUserRC no
      SetEnv PATH=/run/wrappers/bin:/etc/profiles/per-user/${user}/bin:/run/current-system/sw/bin
    Match all
  '';

  systemd.tmpfiles.rules = [
    "d ${home}/projects 0700 ${user} ${user} -"
    "d ${home}/.config 0700 ${user} ${user} -"
    "d ${home}/.config/herdr 0700 ${user} ${user} -"
    "L+ ${home}/.config/herdr/config.toml - - - - ${herdrConfig}"
    "d ${home}/.pi 0700 ${user} ${user} -"
    "d ${home}/.pi/agent 0700 ${user} ${user} -"
    "d ${home}/.pi/agent/extensions 0700 ${user} ${user} -"
    "L+ ${home}/.pi/agent/extensions/herdr-agent-state.ts - - - - ${piHook}"
  ];
}
