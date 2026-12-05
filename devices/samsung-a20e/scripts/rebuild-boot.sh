#!/bin/sh
# Rebuild the kernel package, install it into the device rootfs chroot
# (which regenerates boot.img through mkinitfs) and copy boot.img to ../local/images/.
# Run as root inside WSL.
set -e
# pmbootstrap is installed per user (pip --user); add every user's ~/.local/bin.
for d in /home/*/.local/bin; do PATH="$d:$PATH"; done
export PATH="$PATH:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
here="$(cd "$(dirname "$0")" && pwd)"
images="$here/../local/images"
mkdir -p "$images"
cd /root
sh "$here"/install-port.sh >/dev/null
pmbootstrap --as-root build linux-samsung-a20e
pmbootstrap --as-root chroot -r -- apk upgrade --available linux-samsung-a20e
pmbootstrap --as-root chroot -r -- mkinitfs
cp /root/.local/var/pmbootstrap/chroot_rootfs_samsung-a20e/boot/boot.img "$images"/boot.img
ls -la "$images"/boot.img
