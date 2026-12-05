#!/bin/sh
# Print the phone's partition table (PIT) from Download mode, without rebooting it.
# Run as root inside WSL, with the phone attached through usbipd.
set -e
# pmbootstrap is installed per user (pip --user); add every user's ~/.local/bin.
for d in /home/*/.local/bin; do PATH="$d:$PATH"; done
export PATH="$PATH:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
native=/root/.local/var/pmbootstrap/chroot_native
pmbootstrap --as-root -q chroot --add heimdall -- true
mkdir -p "$native/dev/bus/usb"
mountpoint -q "$native/dev/bus/usb" || mount --bind /dev/bus/usb "$native/dev/bus/usb"
pmbootstrap --as-root -q chroot -- heimdall print-pit --no-reboot \
	| grep -E "Partition Name|Block Count|Flash Filename" | paste - - -
