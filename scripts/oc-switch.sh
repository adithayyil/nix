#!/usr/bin/env bash
# usage: oc-switch [adi-1|adi-2|status]

set -euo pipefail

SECRETS_FILE="/home/adi/nix/secrets/think.yaml"
AUTH_FILE="/home/adi/nix/home/pi/auth.json"

case "${1:-status}" in
  adi-1|adi-2)
    key=$(sops decrypt "$SECRETS_FILE" --extract "[\"opencode\"][\"$1\"]" 2>/dev/null)
    if [[ -z "$key" ]]; then
      echo "Error: could not decrypt $1 key" >&2
      exit 1
    fi
    # Update auth.json with the selected key
    sed -i "s|\"key\": \"!sops decrypt.*\"|\"key\": \"$key\"|" "$AUTH_FILE"
    echo "Switched to $1. Restart pi to apply."
    ;;
  status)
    current=$(sops decrypt "$SECRETS_FILE" --extract '["opencode"]["adi-1"]' 2>/dev/null)
    if grep -q "$current" "$AUTH_FILE"; then
      echo "Current workspace: adi-1"
    else
      echo "Current workspace: adi-2"
    fi
    ;;
  *)
    echo "Usage: $0 [adi-1|adi-2|status]" >&2
    exit 1
    ;;
esac
