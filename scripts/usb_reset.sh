#!/usr/bin/env bash
# rebind AMD xHCI controllers to recover wedged usb
# use after the xHCI host controller dies 

set -e

CONTROLLERS=(0000:07:00.3 0000:07:00.4)
DRIVER=/sys/bus/pci/drivers/xhci_hcd

for pci in "${CONTROLLERS[@]}"; do
    echo "unbind $pci"
    echo "$pci" | sudo tee "$DRIVER/unbind" > /dev/null
done

sleep 1

for pci in "${CONTROLLERS[@]}"; do
    echo "bind $pci"
    echo "$pci" | sudo tee "$DRIVER/bind" > /dev/null
done

echo "done"
