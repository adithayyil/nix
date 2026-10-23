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

    if ! jq -e '."opencode-go".key | type == "string"' "$AUTH_FILE" >/dev/null; then
      echo "Error: auth.json has no valid opencode-go key" >&2
      exit 1
    fi

    tmp=$(mktemp "${AUTH_FILE}.tmp.XXXXXX")
    trap 'rm -f "$tmp"' EXIT
    jq --arg key "$key" '."opencode-go".key = $key' "$AUTH_FILE" >"$tmp"
    mv "$tmp" "$AUTH_FILE"
    trap - EXIT
    echo "Switched to $1. Restart pi to apply."
    ;;
  status)
    adi_1_key=$(sops decrypt "$SECRETS_FILE" --extract '["opencode"]["adi-1"]' 2>/dev/null)
    current_key=$(jq -r '."opencode-go".key // empty' "$AUTH_FILE")
    if [[ -n "$adi_1_key" && "$current_key" == "$adi_1_key" ]]; then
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
