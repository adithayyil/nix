# Rebuild both system and home
default: all

# Rebuild system only
switch:
    nh os switch .

# Rebuild home only
home:
    nh home switch

# Rebuild both system and home
all: switch home

# Stage the system configuration for the next boot
boot:
    nh os boot .

# Test without switching boot
test:
    nh os test .

# Update one flake input
update input:
    nix flake update {{quote(input)}}

# Update one input and rebuild both
upgrade input: (update input) all

# Rollback to previous
rollback:
    sudo nixos-rebuild switch --rollback

# Clean old generations (7 days)
clean:
    sudo nix-collect-garbage --delete-older-than 7d

# Check flake
lint:
    nix flake check

# Check secrets are encrypted to the .sops.yaml recipients
rekey:
    ./scripts/sops-check.sh

# Install the repo git hooks (once per clone)
hooks:
    git config core.hooksPath .githooks

# Format all nix files
fmt:
    find . -name '*.nix' -exec nixfmt {} +

# Toggle always-on display (pause/resume swayidle)
aod:
    aod

# Build config for a host
build host:
    nh os build --hostname {{quote(host)}} --out-link ./result .

