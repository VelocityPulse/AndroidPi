#!/bin/sh
# Build the BOOT image flashed on the phone, from sources only:
#   - the kernel package linux-samsung-a20e (physwizz tree),
#   - the pmOS initramfs of the device package, with two fixes applied
#     (initramfs-fixes.sed), recompressed as xz (a gzip initramfs does not fit
#     in the 36 MiB BOOT partition together with the kernel).
# pmbootstrap's own boot.img is not usable on this phone for those reasons.
# Output: ../local/images/boot-a20e.img. Run as root inside WSL.
# KERNEL_FILE=<Image> swaps the kernel (e.g. the one extracted from TWRP).
set -e
for d in /home/*/.local/bin; do PATH="$d:$PATH"; done
export PATH="$PATH:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
here="$(cd "$(dirname "$0")" && pwd)"
images="$here/../local/images"
R=/root/.local/var/pmbootstrap/chroot_rootfs_samsung-a20e
mkdir -p "$images"
cd /root

sh "$here"/install-port.sh >/dev/null
# Restore the stock initramfs scripts, dropping any hand edit or debug probe
pmbootstrap --as-root chroot -r -- apk fix --reinstall postmarketos-initramfs
pmbootstrap --as-root build linux-samsung-a20e
pmbootstrap --as-root build device-samsung-a20e
pmbootstrap --as-root chroot -r -- apk upgrade --available linux-samsung-a20e device-samsung-a20e
pmbootstrap --as-root chroot -r -- mkinitfs

# Unpack the initramfs, apply the fixes to the stock functions, check the result
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
zcat "$R/boot/initramfs" > "$tmp/initramfs.orig.cpio"
x="$tmp/x"
mkdir "$x"
( cd "$x" && cpio -idm --quiet < ../initramfs.orig.cpio )
sed -i -f "$here"/initramfs-fixes.sed "$x/init_functions.sh"
grep -q "a20e: generic usb setup skipped" "$x/init_functions.sh" || { echo "USB fix did not apply"; exit 1; }
grep -q -- "--direct-io=off" "$x/init_functions.sh" || { echo "direct-io fix did not apply"; exit 1; }
! grep -rl "dbg_mark\|DEBUG PROBE" "$x" >/dev/null 2>&1 || { echo "debug probe in initramfs"; exit 1; }
[ -f "$x/hooks/00-device-samsung-a20e.sh" ] || { echo "USB hook missing"; exit 1; }
# Repack the whole tree (this exact method is the one validated on the phone)
( cd "$x" && find . | sort | cpio -o -H newc --quiet --owner 0:0 ) > "$tmp/initramfs.cpio"

# xz as the 4.4 kernel wants it: CRC32 check, no BCJ filter, and a small (1 MiB)
# dictionary: the kernel allocates it while unpacking, a 64 MiB one (xz -9
# default) makes the early boot loop.
xz --check=crc32 --lzma2=preset=9e,dict=1MiB -c "$tmp/initramfs.cpio" > "$tmp/initramfs.xz"

python3 "$here"/make-bootimg.py "$images"/boot-a20e.img \
	--kernel-file "${KERNEL_FILE:-$R/boot/vmlinuz}" --ramdisk-file "$tmp/initramfs.xz" \
	--cmdline-from "$R/boot/boot.img"
size=$(wc -c < "$images"/boot-a20e.img)
[ "$size" -le 37748736 ] || { echo "image too big for BOOT: $size"; exit 1; }
echo "OK: $images/boot-a20e.img ($size bytes)"
