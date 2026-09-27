#!/usr/bin/env bash
# Toggle always-on display: pauses swayidle (no dim/lock/DPMS) or resumes it.
set -euo pipefail

if systemctl --user --quiet is-active swayidle.service; then
    systemctl --user stop swayidle.service
    brightnessctl -r
    swaymsg 'output * dpms on'
    notify-send -a aod "Always-on display: ON" "swayidle paused"
else
    systemctl --user start swayidle.service
    notify-send -a aod "Always-on display: OFF" "swayidle resumed"
fi
