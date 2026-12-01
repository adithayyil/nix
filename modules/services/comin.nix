{ inputs, ... }:

{
  imports = [
    inputs.comin.nixosModules.comin
    ./comin-status.nix
  ];

  services.comin = {
    enable = true;
    buildTimeout = 3600;
    remotes = [
      {
        name = "origin";
        url = "https://codeberg.org/adithayyil/nix.git";
        branches.main.name = "main";
      }
    ];
  };
}
