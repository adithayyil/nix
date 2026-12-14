#!/usr/bin/env bash
# fail if a secrets file is not encrypted to the recipients .sops.yaml assigns
set -euo pipefail

repo=$(git rev-parse --show-toplevel 2>/dev/null || pwd)
cd "$repo"

# Check disposable copies; preserve paths for .sops.yaml's creation rules.
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
mkdir "$tmp/secrets"

case ${1:-} in
    --staged)
        mapfile -d '' -t files < <(git ls-files -z -- ':(glob)secrets/*.yaml')
        for f in .sops.yaml "${files[@]}"; do
            git cat-file blob ":$f" > "$tmp/$f"
        done
        ;;
    '')
        shopt -s nullglob
        files=(secrets/*.yaml)
        cp .sops.yaml "$tmp/"
        for f in "${files[@]}"; do
            cp "$f" "$tmp/$f"
        done
        ;;
    *)
        echo "usage: ${0##*/} [--staged]" >&2
        exit 2
        ;;
esac

if [ "${#files[@]}" -eq 0 ]; then
    echo "no secrets/*.yaml in the selected snapshot" >&2
    exit 1
fi

cd "$tmp"
needs_rekey=0
for f in "${files[@]}"; do
    cp "$f" original.yaml
    if ! sops --config .sops.yaml updatekeys --yes "$f" >/dev/null 2>&1; then
        echo "cannot rekey $f (invalid config or missing decryption key?)" >&2
        needs_rekey=1
    elif ! cmp -s original.yaml "$f"; then
        echo "$f is not encrypted to the selected .sops.yaml recipients" >&2
        needs_rekey=1
    fi
done

if [ "$needs_rekey" -ne 0 ]; then
    echo "run sops updatekeys on each affected file and stage any corrections before committing" >&2
    exit 1
fi
