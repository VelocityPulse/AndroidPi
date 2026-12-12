#!/bin/sh
# Run as root ON the phone: write a boot image to the BOOT partition and
# verify it. Keeps the previous BOOT content next to the new image as
# <image>.previous. Does not reboot.
# Usage: doas sh flash-boot-on-phone.sh /home/user/boot-physwizz.img
set -e
img="$1"
boot=/dev/mmcblk0p15
[ -f "$img" ] || { echo "no such image: $img"; exit 1; }
# Make sure p15 is really BOOT before writing to it
grep -qi "PARTNAME=boot$" /sys/class/block/mmcblk0p15/uevent || { echo "p15 is not BOOT"; exit 1; }
size=$(wc -c < "$img")
[ "$size" -le 37748736 ] || { echo "image bigger than the 36 MiB BOOT partition"; exit 1; }
echo "backing up the current BOOT..."
dd if="$boot" of="$img.previous" bs=1048576 2>/dev/null
dd if="$img" of="$boot" bs=1048576 conv=fsync 2>/dev/null
sync
echo "verifying..."
want=$(md5sum < "$img" | cut -d' ' -f1)
got=$(head -c "$size" "$boot" | md5sum | cut -d" " -f1)
echo "wanted $want"
echo "read   $got"
[ "$want" = "$got" ] && echo "BOOT FLASH OK" || { echo "BOOT FLASH MISMATCH"; exit 1; }
