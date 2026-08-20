{
  description = "nixos conf for think";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    nixpkgs-stable.url = "github:NixOS/nixpkgs/nixos-24.05";

    home-manager = {
      url = "github:nix-community/home-manager";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    sops-nix = {
      url = "github:Mic92/sops-nix";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    copyparty.url = "github:9001/copyparty";

    nvf = {
      url = "github:NotAShelf/nvf";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    comin = {
      url = "github:nlewo/comin";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    flipp-mcp = {
      url = "github:adithayyil/flipp-mcp";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    # Private — see profiles/server/nix-conf.nix for netrc/token setup.
    ragtag = {
      url = "github:adithayyil/ragtag";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    space = {
      url = "git+https://codeberg.org/adithayyil/space.git";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      nixpkgs,
      nixpkgs-stable,
      home-manager,
      sops-nix,
      copyparty,
      nvf,
      comin,
      flipp-mcp,
      ragtag,
      space,
      ...
    }:
    let
      mkSystem =
        configName: hostname:
        nixpkgs.lib.nixosSystem {
          system = "x86_64-linux";
          specialArgs = {
            inherit
              hostname
              copyparty
              sops-nix
              comin
              flipp-mcp
              ragtag
              space
              ;
          };
          modules = [
            ./hosts/${configName}/configuration.nix
            ./modules/ragtag.nix
          ];
        };
    in
    {
      nixosConfigurations = {
        think = mkSystem "think" "think";
        meth = mkSystem "meth" "meth";
      };

      homeConfigurations."adi@think" = home-manager.lib.homeManagerConfiguration {
        pkgs = import nixpkgs {
          system = "x86_64-linux";
          config.allowUnfree = true;
        };
        extraSpecialArgs = {
          pkgs-stable = import nixpkgs-stable {
            system = "x86_64-linux";
            config.allowUnfree = true;
          };
        };
        modules = [
          nvf.homeManagerModules.default
          ./home
        ];
      };
    };
}
