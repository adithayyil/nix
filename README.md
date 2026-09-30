# nix

My NixOS flake with multi-host support and standalone home-manager.

## Hosts

- **think**: desktop
- **meth**: server

## Structure

```
~/nix/
├── flake.nix            # Flake entry point
├── justfile             # Task automation
├── hosts/               # Per-host configs
├── common/              # Shared across all hosts
├── profiles/            # Role-based (desktop, server)
├── programs/            # System programs
├── pkgs/                # Custom packages
└── home/                # Home-manager (standalone, user-level)
```

## Usage

### Desktop
```bash
just                # Rebuild system + HM 
just switch         # System only
just home           # HM only
just upgrade        # Update flake + rebuild
```

### Server

self deployment via comin.
reports pass/fail to the commit status

### Secrets
```bash
sops secrets/meth.yaml     # Edit meth's encrypted secrets (age keys required)
just rekey                 # Verify the files match .sops.yaml recipients
just hooks                 # Block commits that would need `sops updatekeys`
```

**Age keys**:
- Desktop: `~/.config/sops/age/keys.txt`
- Server: `/var/lib/sops-nix/key.txt`

