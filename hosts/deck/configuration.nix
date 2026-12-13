{ inputs, pkgs, ... }:

{
  imports = [
    ./hardware.nix
    ../../modules/base/nix.nix
    ../../modules/base/users.nix
    ../../modules/desktop/firefox.nix

    inputs.jovian.nixosModules.default
  ];

  boot.loader.systemd-boot.enable = true;
  boot.loader.efi.canTouchEfiVariables = true;

  networking.networkmanager.enable = true;

  time.timeZone = "America/Toronto";

  environment.systemPackages = with pkgs; [
    git
    just
    protonup-qt
  ];

  services.desktopManager.plasma6.enable = true;

  security.rtkit.enable = true;
  services.pipewire = {
    enable = true;
    alsa.enable = true;
    alsa.support32Bit = true;
    pulse.enable = true;
  };

  jovian.devices.steamdeck.enable = true;
  jovian.steam = {
    enable = true;
    autoStart = true;
    user = "adi";
    desktopSession = "plasma";
  };

  services.openssh = {
    enable = true;
    authorizedKeysInHomedir = false;

    settings = {
      KexAlgorithms = [ "mlkem768x25519-sha256" ];
      HostKeyAlgorithms = "ssh-mldsa44-ed25519";
      PubkeyAcceptedAlgorithms = "ssh-mldsa44-ed25519";
      AuthenticationMethods = "publickey";
      PasswordAuthentication = false;
      KbdInteractiveAuthentication = false;
      PermitRootLogin = "no";
    };
  };

  users.users.adi.openssh.authorizedKeys.keyFiles = [ ./keys/adi-think.pub ];

  # DO NOT CHANGE
  system.stateVersion = "26.05";
}
