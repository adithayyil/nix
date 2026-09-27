#!/usr/bin/env bash
set -euo pipefail

notify() {
    command -v notify-send >/dev/null 2>&1 && notify-send "$@" || true
}

status=$(wpctl status)

# Usable sink IDs, excluding HDMI/DisplayPort outputs.
sinks=()
while IFS= read -r id; do
    sinks+=("$id")
done < <(
    awk '/Sinks:/,/Sources:/' <<<"$status" \
        | grep -E "^\s+│\s+\*?\s*[0-9]+\." \
        | grep -vE "HDMI|DisplayPort" \
        | grep -oP '^\s+│\s+\*?\s*\K\d+'
)

if [ ${#sinks[@]} -eq 0 ]; then
    notify "Audio Switcher" "No sinks found"
    exit 1
fi

# Current active sink ID (empty if none is marked default).
current=$(
    awk '/Sinks:/,/Sources:/' <<<"$status" \
        | grep -E "^\s+│\s+\*\s*[0-9]+\." \
        | grep -oP '^\s+│\s+\*\s*\K\d+'
) || current=""

# Find next sink in the cycle.
next_sink=""
for i in "${!sinks[@]}"; do
    if [ "${sinks[$i]}" = "$current" ]; then
        next_sink="${sinks[$(( (i + 1) % ${#sinks[@]} ))]}"
        break
    fi
done
[ -n "$next_sink" ] || next_sink="${sinks[0]}"

wpctl set-default "$next_sink"

node_name=$(pw-cli info "$next_sink" | grep "node.name" | grep -oP '"\K[^"]+') || node_name=""

# Move all active streams to the new sink.
if [ -n "$node_name" ]; then
    if ! inputs=$(pactl list short sink-inputs); then
        notify "Audio Switcher" "pactl failed"
        exit 1
    fi
    while read -r input_id; do
        pactl move-sink-input "$input_id" "$node_name"
    done < <(awk '{print $1}' <<<"$inputs")
fi

sink_name=$(
    awk '/Sinks:/,/Sources:/' <<<"$status" \
        | grep -E "^\s+│\s+\*?\s*${next_sink}\." \
        | sed -E 's/^\s+│\s+\*?\s*[0-9]+\.\s+//' \
        | sed 's/\s\+\[vol:.*\]$//'
) || sink_name="sink $next_sink"

notify "Audio Output" "$sink_name"
