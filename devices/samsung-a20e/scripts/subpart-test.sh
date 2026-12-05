#!/bin/sh
# Run inside the pmOS initramfs chroot: reproduce mount_subpartitions.
/bin/busybox --install -s 2>/dev/null
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
p=/dev/mmcblk0p25
echo "fdisk count: $(fdisk -l "$p" 2>/dev/null | grep -cE '^ +[0-9]|^'"$p")"
loop=$(losetup --show -Pf --direct-io=off "$p"); echo "loop=$loop rc=$?"
sleep 1
ls -la /dev/loop*p* 2>&1 | head; grep loop /proc/partitions
echo "blkid uuid: $(blkid --uuid d9a13163-d7e4-4c64-9f21-a44357a2d839)"
blkid "${loop}p1" "${loop}p2"
which blkid; ls -la "$(which blkid)"
losetup -d "$loop"
