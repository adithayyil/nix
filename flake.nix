{
  description = "NixOS + home-manager flake for think, meth, palace, and deck";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    nixpkgs-stable.url = "github:NixOS/nixpkgs/nixos-24.05";

    # Jovian tracks unstable independently of the workstation and servers.
    nixpkgs-deck.url = "github:NixOS/nixpkgs/nixos-unstable";
    jovian = {
      url = "github:Jovian-Experiments/Jovian-NixOS";
      inputs.nixpkgs.follows = "nixpkgs-deck";
    };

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

    # Private inputs authenticate via common/sops.nix access-tokens.
    ragtag = {
      url = "github:adithayyil/ragtag";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    # Pinned rev deliberately: hermes is Tier 2 on NixOS and comin auto-deploys
    # meth, so upstream main must not reach the server unvetted.
    hermes-agent = {
      url = "github:NousResearch/hermes-agent/34e09bff7861f18b8d1c52bf787d55b2fe30d1d4";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      nixpkgs-stable,
      home-manager,
      ...
    }@inputs:
    let
      system = "x86_64-linux";

      pkgs = import nixpkgs {
        inherit system;
        config.allowUnfree = true;
      };

      pkgs-stable = import nixpkgs-stable {
        inherit system;
        config.allowUnfree = true;
      };

      mkSystem =
        host:
        nixpkgs.lib.nixosSystem {
          inherit system;
          specialArgs = {
            inherit (inputs)
              copyparty
              sops-nix
              comin
              flipp-mcp
              ragtag
              hermes-agent
              ;
            hostname = host;
          };
          modules = [
            ./hosts/${host}/configuration.nix
            ./modules/ragtag.nix
          ];
        };
    in
    {
      formatter.${system} = pkgs.nixfmt;

      nixosConfigurations = {
        think = mkSystem "think";
        meth = mkSystem "meth";
        palace = mkSystem "palace";
        deck = inputs.nixpkgs-deck.lib.nixosSystem {
          inherit system;
          modules = [
            ./hosts/deck/configuration.nix
            inputs.jovian.nixosModules.default
          ];
        };
      };

      checks.${system} = {
        home = self.homeConfigurations."adi@think".activationPackage;

        # structural only, needs no decryption key
        sops-files-parse =
          pkgs.runCommand "sops-files-parse"
            {
              src = ./secrets;
              nativeBuildInputs = [
                pkgs.jq
                pkgs.sops
              ];
            }
            ''
              for f in *.yaml; do
                if [ "$(sops filestatus "$f" | jq -r .encrypted)" != true ]; then
                  echo "secrets/$f is not a sops-encrypted document" >&2
                  exit 1
                fi
              done
              touch $out
            '';
      };

      homeConfigurations."adi@think" = home-manager.lib.homeManagerConfiguration {
        inherit pkgs;
        extraSpecialArgs = { inherit pkgs-stable; };
        modules = [
          inputs.nvf.homeManagerModules.default
          inputs.sops-nix.homeManagerModules.default
          ./home
        ];
      };
    };
}
