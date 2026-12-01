# NixOS workstation & homelab

My personal NixOS setup, managed from a single flake.

| Role | Hosts |
| --- | --- |
| Daily workstation | [`think`](hosts/think) |
| Handheld gaming | [`deck`](hosts/deck) |
| Home servers | [`meth`](hosts/meth), [`palace`](hosts/palace) |

## Quick reference

```sh
just          # apply NixOS and Home Manager
just switch   # apply NixOS on the current host
just home     # apply Home Manager
just boot     # stage NixOS for the next boot
just test     # try a change without making it the boot default
just fmt      # format Nix files
just lint     # check the flake
```

For servers enrolled in [comin](https://github.com/nlewo/comin), pushing to
Codeberg `main` is a deploy. Check the result on Codeberg or in the server’s
journal with `sudo journalctl -u comin`.

## Where to make changes

- [`hosts/`](hosts) selects what runs on each machine, using shared modules
  from [`common/`](common) and [`profiles/`](profiles).
- [`home/`](home) owns the workstation’s user environment, from Sway bindings
  to shell tools. [`pkgs/`](pkgs) holds custom builds and package overrides.
- [`flake.lock`](flake.lock) pins dependencies. [`secrets/`](secrets) holds
  SOPS-encrypted secrets, decrypted at runtime on the hosts that need them.
