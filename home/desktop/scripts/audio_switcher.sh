#!/usr/bin/env bash

notify() {
    command -v notify-send &> /dev/null && notify-send "$@" || true
}

# Get list of all sink IDs
sinks=($(wpctl status | awk '/Sinks:/,/Sources:/' | grep -E "^\s+│\s+\*?\s*[0-9]+\." | grep -oP '^\s+│\s+\*?\s*\K\d+'))

[ ${#sinks[@]} -eq 0 ] && { notify "Audio Switcher" "No sinks found"; exit 1; }

# Get current active sink ID
current=$(wpctl status | awk '/Sinks:/,/Sources:/' | grep -E "^\s+│\s+\*\s*[0-9]+\." | grep -oP '^\s+│\s+\*\s*\K\d+')

# Find next sink in the cycle
next_sink=""
for i in "${!sinks[@]}"; do
    if [ "${sinks[$i]}" = "$current" ]; then
        # Get next index (wrap around to 0 if at end)
        next_idx=$(( (i + 1) % ${#sinks[@]} ))
        next_sink="${sinks[$next_idx]}"
        break
    fi
done

# If current not found, use first sink
[ -z "$next_sink" ] && next_sink="${sinks[0]}"

# Switch to next sink
wpctl set-default "$next_sink"

# Move all active streams to new sink
pactl list short sink-inputs | awk '{print $1}' | while read -r input_id; do
    pactl move-sink-input "$input_id" "$next_sink" 2>/dev/null
done

# Get sink name for notification
sink_name=$(wpctl status | awk '/Sinks:/,/Sources:/' | grep -E "^\s+│\s+\*?\s*${next_sink}\." | sed -E 's/^\s+│\s+\*?\s*[0-9]+\.\s+//' | sed 's/\s\+\[vol:.*\]$//')

notify "Audio Output" "$sink_name"
