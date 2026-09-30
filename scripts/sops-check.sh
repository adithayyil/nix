#!/usr/bin/env bash
# fail if a secrets file is not encrypted to the recipients .sops.yaml assigns
set -euo pipefail

repo=$(git rev-parse --show-toplevel 2>/dev/null || pwd)
cd "$repo"

shopt -s nullglob
files=(secrets/*.yaml)
if [ "${#files[@]}" -eq 0 ]; then
    echo "no secrets/*.yaml under $repo" >&2
    exit 1
fi

# creation rules come from the .sops.yaml above the file, so keep the path
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/secrets"
cp .sops.yaml "$tmp/"

needs_rekey=0
for f in "${files[@]}"; do
    cp "$f" "$tmp/$f"
    if ! sops updatekeys --yes "$tmp/$f" >/dev/null 2>&1; then
        echo "cannot rekey $f (no age key?)" >&2
        needs_rekey=1
    elif ! diff -q "$f" "$tmp/$f" >/dev/null; then
        echo "$f is not encrypted to the current .sops.yaml recipients" >&2
        needs_rekey=1
    fi
done

if [ "$needs_rekey" -ne 0 ]; then
    echo "run: sops updatekeys secrets/*.yaml" >&2
    exit 1
fi