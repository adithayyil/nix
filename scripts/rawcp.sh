#!/usr/bin/env bash
# rawcp: mount an SD card and copy .CR2 files into ~/pix/raw/YYYY/YYYY-MM-DD
# Usage: rawcp <device>   (ex. sda1 or /dev/sda1)

set -euo pipefail

DEST_ROOT="$HOME/pix/raw"

if [[ $# -lt 1 ]]; then
    echo "usage: $(basename "$0") <device>   (ex. sda1 or /dev/sda1)" >&2
    exit 1
fi

DEV="$1"
[[ "$DEV" != /dev/* ]] && DEV="/dev/$DEV"

if [[ ! -b "$DEV" ]]; then
    echo "$DEV is not a block device (check 'lsblk')" >&2
    exit 1
fi

echo "mounting $DEV"
udisksctl mount -b "$DEV" 2>&1 | grep -v AlreadyMounted || true

MOUNT_POINT=$(findmnt -n -o TARGET "$DEV" || true)
if [[ -z "$MOUNT_POINT" ]]; then
    echo "could not determine mount point for $DEV" >&2
    exit 1
fi
echo "mounted at $MOUNT_POINT"

DEST="$DEST_ROOT/$(date +%Y/%Y-%m-%d)"
mkdir -p "$DEST"

echo "copying .CR2 files -> $DEST"
rsync -av --progress \
    --include='*/' \
    --include='*.CR2' --include='*.cr2' \
    --exclude='*' \
    "$MOUNT_POINT"/ "$DEST"/

find "$DEST" -type d -empty -delete

echo "verifying checksums"
SRC_SUMS=$(cd "$MOUNT_POINT" && find . -type f -iname '*.CR2' -exec md5sum {} \; | sort)
DST_SUMS=$(cd "$DEST"        && find . -type f              -exec md5sum {} \; | sort)

if ! diff <(echo "$SRC_SUMS") <(echo "$DST_SUMS"); then
    echo "checksum mismatch" >&2
    exit 1
fi
echo "ok — all files match"

echo "unmounting $DEV"
udisksctl unmount -b "$DEV"

echo "done: $DEST"
