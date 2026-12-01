# NixOS configuration

Personal NixOS and Home Manager configuration for a workstation, a Steam Deck,
and a homelab. Use it as a reference, not an installer: it depends on my
hardware and credentials.

| Host | Role |
| --- | --- |
| [`think`](hosts/think) | Sway workstation |
| [`deck`](hosts/deck) | Steam Deck running Jovian |
| [`meth`](hosts/meth), [`palace`](hosts/palace) | Home servers |

## Apply changes

From the checkout on `think` or `deck`, run `just switch` to apply NixOS. On
`think`, `just home` applies Home Manager and `just` applies both. See
`just --list` for other recipes.

The servers build and deploy from Codeberg `main` with
[comin](https://github.com/nlewo/comin). Check the commit status on Codeberg
or run `sudo journalctl -u comin` on the server.

## Layout

[`flake.nix`](flake.nix) wires the outputs. Each host in [`hosts/`](hosts)
selects shared NixOS config from [`modules/`](modules). [`home/`](home) holds
the standalone Home Manager config; [`pkgs/`](pkgs) holds package recipes and
[`secrets/`](secrets) holds SOPS-encrypted files.
