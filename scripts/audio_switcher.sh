#!/usr/bin/env bash

notify() {
    command -v notify-send &> /dev/null && notify-send "$@" || true
}

# Get list of usable sink IDs (filter out HDMI sinks)
sinks=($(wpctl status | awk '/Sinks:/,/Sources:/' | grep -E "^\s+│\s+\*?\s*[0-9]+\." | grep -v "HDMI" | grep -v "DisplayPort" | grep -oP '^\s+│\s+\*?\s*\K\d+'))

[ ${#sinks[@]} -eq 0 ] && { notify "Audio Switcher" "No sinks found"; exit 1; }

# Get current active sink ID
current=$(wpctl status | awk '/Sinks:/,/Sources:/' | grep -E "^\s+│\s+\*\s*[0-9]+\." | grep -oP '^\s+│\s+\*\s*\K\d+')

# Find next sink in the cycle
next_sink=""
for i in "${!sinks[@]}"; do
    if [ "${sinks[$i]}" = "$current" ]; then
        next_idx=$(( (i + 1) % ${#sinks[@]} ))
        next_sink="${sinks[$next_idx]}"
        break
    fi
done

# If current not found, use first sink
[ -z "$next_sink" ] && next_sink="${sinks[0]}"

# Switch to next sink
wpctl set-default "$next_sink"

# Get the node.name for pactl
node_name=$(pw-cli info "$next_sink" 2>/dev/null | grep "node.name" | grep -oP '"\K[^"]+')

# Move all active streams to new sink
if [ -n "$node_name" ]; then
    pactl list short sink-inputs 2>/dev/null | awk '{print $1}' | while read -r input_id; do
        pactl move-sink-input "$input_id" "$node_name" 2>/dev/null
    done
fi

# Get sink name for notification
sink_name=$(wpctl status | awk '/Sinks:/,/Sources:/' | grep -E "^\s+│\s+\*?\s*${next_sink}\." | sed -E 's/^\s+│\s+\*?\s*[0-9]+\.\s+//' | sed 's/\s\+\[vol:.*\]$//')

notify "Audio Output" "$sink_name"
