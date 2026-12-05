#!/bin/sh
# Run inside the pmOS initramfs chroot: one pass of the debug writer.
echo "MARK chroot-test $(cat /proc/uptime)" >> /dbg.txt
cache=""
for d in /sys/class/block/mmcblk0p*; do
	grep -q "PARTNAME=cache" "$d/uevent" 2>/dev/null || continue
	cache="/dev/$(basename "$d")"
	[ -b "$cache" ] || mknod "$cache" b "$(sed -n 's/MAJOR=//p' "$d/uevent")" "$(sed -n 's/MINOR=//p' "$d/uevent")"
done
echo "cache=$cache"
{ echo "== WRITER test cache=$cache"; cat /dbg.txt; } > /dbg_dump.txt
dd if=/dbg_dump.txt of="$cache" bs=4096 conv=notrunc && sync && echo written
