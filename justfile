# Rebuild both system and home
default: all

# Rebuild system only
switch:
    nh os switch

# Rebuild home only
home:
    nh home switch

# Rebuild both system and home
all: switch home

# Test without switching boot
test:
    sudo nixos-rebuild test --flake .

# Update flake inputs
update:
    nix flake update

# Update flake and rebuild both
upgrade: update all

# Rollback to previous
rollback:
    sudo nixos-rebuild switch --rollback

# Clean old generations (7 days)
clean:
    sudo nix-collect-garbage --delete-older-than 7d

# Check flake
lint:
    nix flake check

# Build config for a host (no deploy)
build host="meth":
    nix build .#nixosConfigurations.{{host}}.config.system.build.toplevel

# Deploy to a host
deploy host="meth":
    #!/usr/bin/env bash
    if [[ "{{host}}" == "$(hostname)" ]]; then
        echo "Error: Cannot deploy to local host '{{host}}'. Use 'just switch' instead."
        exit 1
    fi
    if ! nix eval .#deploy.nodes.{{host}} --quiet 2>/dev/null; then
        echo "Error: Deploy node '{{host}}' not found in flake."
        available=$(nix eval .#deploy.nodes --apply builtins.attrNames --json 2>/dev/null | sed 's/\[//;s/\]//;s/"//g;s/,/ /g')
        echo "Available nodes: $available"
        exit 1
    fi
    deploy .#{{host}} --skip-checks

# Update and deploy to a host
deploy-upgrade host="meth": update
    @just deploy {{host}}

# Clean generations on a host
clean-remote host="meth":
    ssh {{host}} "sudo nix-collect-garbage --delete-older-than 7d"
