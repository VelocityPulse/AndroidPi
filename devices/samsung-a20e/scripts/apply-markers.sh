#!/bin/sh
# Temporary debug build: pristine initramfs scripts + direct-io off + stage
# markers + periodic probe, then rebuild boot.img into ../local/images/test-markers.img.
set -e
# pmbootstrap is installed per user (pip --user); add every user's ~/.local/bin.
for d in /home/*/.local/bin; do PATH="$d:$PATH"; done
export PATH="$PATH:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
here="$(cd "$(dirname "$0")" && pwd)"
images="$here/../local/images"
mkdir -p "$images"
R=/root/.local/var/pmbootstrap/chroot_rootfs_samsung-a20e
I=$R/usr/share/initramfs
cd /root
pmbootstrap --as-root chroot -r -- apk fix postmarketos-initramfs >/dev/null 2>&1
grep -c "dbg_mark\|DEBUG PROBE" $I/init.sh || true
sed -i 's/--direct-io=on/--direct-io=off/' $I/init_functions.sh
python3 "$here"/apply-markers.py $I/init.sh
# probe replaced by dbg_writer
grep -n "dbg_mark \|DEBUG PROBE\|direct-io" $I/init.sh $I/init_functions.sh
sh -n $I/init.sh && echo syntax-ok
pmbootstrap --as-root chroot -r -- mkinitfs >/dev/null 2>&1
cp $R/boot/boot.img "$images"/test-markers.img
ls -l "$images"/test-markers.img
