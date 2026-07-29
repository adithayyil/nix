#!/usr/bin/env bash
# rawcp: mount an SD card and copy .CR2 files into ~/pix/raw/YYYY/YYYY-MM-DD
# Sorted by EXIF DateTimeOriginal (shutter time), not import time.
# Already-copied files are tracked in a per-card manifest so re-runs are fast.
# Usage: rawcp <device>   (ex. sda1 or /dev/sda1)

set -euo pipefail

DEST_ROOT="$HOME/pix/raw"
CACHE_DIR="$HOME/.cache/rawcp"

die() {
    echo "$*" >&2
    exit 1
}

[[ $# -ge 1 ]] || die "usage: $(basename "$0") <device>   (ex. sda1 or /dev/sda1)"

DEV="$1"
[[ "$DEV" == /dev/* ]] || DEV="/dev/$DEV"
[[ -b "$DEV" ]] || die "$DEV is not a block device (check 'lsblk')"

echo "mounting $DEV"
udisksctl mount -b "$DEV" 2>&1 | grep -v AlreadyMounted || true

MOUNT_POINT=$(findmnt -n -o TARGET "$DEV") || die "could not determine mount point for $DEV"
echo "mounted at $MOUNT_POINT"

TODO=$(mktemp)
cleanup() {
    echo "unmounting $DEV"
    udisksctl unmount -b "$DEV" || true
    rm -f "$TODO"
}
trap cleanup EXIT

CARD_ID=$(blkid -s UUID -o value "$DEV" 2>/dev/null || echo "$DEV")
MANIFEST="$CACHE_DIR/$CARD_ID.manifest"
mkdir -p "$CACHE_DIR"
touch "$MANIFEST"

# only copy files this card's manifest doesn't already know about
while IFS= read -r -d '' path; do
    name=$(basename "$path")
    grep -qxF "$name" "$MANIFEST" || printf '%s\n' "$path"
done < <(find "$MOUNT_POINT" -iname '*.CR2' -print0) > "$TODO"

if [[ ! -s "$TODO" ]]; then
    echo "nothing new on card (manifest: $MANIFEST)"
    echo "done: $DEST_ROOT"
    exit 0
fi

echo "copying $(wc -l < "$TODO") new .CR2 files -> $DEST_ROOT/YYYY/YYYY-MM-DD (by EXIF date)"
exiftool -@ "$TODO" -progress -fast2 -o . \
    -d "$DEST_ROOT/%Y/%Y-%m-%d" \
    '-Directory<DateTimeOriginal' \
    -if "not -e \"$DEST_ROOT/\${DateTimeOriginal;DateFmt('%Y/%Y-%m-%d')}/\$FileName\"" \
    2>/dev/null || true

xargs -a "$TODO" -I{} basename {} >> "$MANIFEST"

echo "done: $DEST_ROOT"
