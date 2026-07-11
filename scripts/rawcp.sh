#!/usr/bin/env bash
# rawcp: mount an SD card and copy .CR2 files into ~/pix/raw/YYYY/YYYY-MM-DD
# Sorted by EXIF DateTimeOriginal (shutter time), not import time.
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

trap 'echo "unmounting $DEV"; udisksctl unmount -b "$DEV" || true' EXIT

echo "copying .CR2 files -> $DEST_ROOT/YYYY/YYYY-MM-DD (by EXIF date)"
exiftool -r -progress -o . \
    -d "$DEST_ROOT/%Y/%Y-%m-%d" \
    '-Directory<DateTimeOriginal' \
    -ext CR2 \
    -if "not -e \"$DEST_ROOT/\${DateTimeOriginal;DateFmt('%Y/%Y-%m-%d')}/\$FileName\"" \
    "$MOUNT_POINT" || true

echo "done: $DEST_ROOT"
