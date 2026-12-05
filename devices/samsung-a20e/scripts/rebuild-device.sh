#!/bin/sh
# Rebuild the device package, install it into the rootfs chroot, regenerate
# the initramfs and boot.img, and copy boot.img to ../local/images/. Run as root in WSL.
set -e
# pmbootstrap is installed per user (pip --user); add every user's ~/.local/bin.
for d in /home/*/.local/bin; do PATH="$d:$PATH"; done
export PATH="$PATH:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
here="$(cd "$(dirname "$0")" && pwd)"
images="$here/../local/images"
mkdir -p "$images"
cd /root
sh "$here"/install-port.sh >/dev/null
pmbootstrap --as-root build device-samsung-a20e
pmbootstrap --as-root chroot -r -- apk upgrade --available device-samsung-a20e
pmbootstrap --as-root chroot -r -- mkinitfs
boot=/root/.local/var/pmbootstrap/chroot_rootfs_samsung-a20e/boot
od -A n -t x1 -N 4 "$boot/initramfs"
cp "$boot/boot.img" "$images"/boot.img
