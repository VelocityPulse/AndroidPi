# Working methods that have proven themselves

## Fast iteration loop via TWRP (no Download mode)

TWRP in RECOVERY provides a root shell over adb. An attempt takes 30 s of PC time and one key combination.

1. Build the image (WSL, `pmbootstrap --as-root chroot -r -- mkinitfs`, then `devices/samsung-a20e/scripts/make-bootimg.py` when mixing kernel and ramdisk).
2. `adb push image /tmp/boot.img`, then `dd if=/tmp/boot.img of=/dev/block/mmcblk0p15 bs=1048576`, checking the md5 read back.
3. `adb reboot`, then watch USB from Windows (`Get-PnpDevice`, VID_04E8) for **at least 3 to 4 minutes**.
4. Back to TWRP: **Volume down + Power** until it shuts off, then immediately **Volume up + Power** until the logo.

eMMC partitions: MISC p14, BOOT p15, RECOVERY p16, DTB p17, DTBO p18, SYSTEM p25, CACHE p28, USERDATA p32.

Under Git Bash, prefix adb or wsl commands containing `/…` paths with `MSYS_NO_PATHCONV=1`.

## Boot probe on the CACHE partition

`devices/samsung-a20e/scripts/apply-markers.py` modifies `init.sh` in the chroot:
- `dbg_mark` appends "step + uptime" to `/dbg.txt` and to `/dev/kmsg`;
- `dbg_writer`, started right after `mount_proc_sys_dev`, waits for the `cache` partition (via `PARTNAME=cache` in uevent), then copies there every second the markers, `ps`, the USB state, `ifconfig`, the init log and `dmesg`.

Reading from TWRP: `adb shell dd if=/dev/block/mmcblk0p28 bs=4096 count=256 > dump.bin`, then cut at the first null byte.

The probe dies at `switch_root` (pmOS kills the `sh` processes). After that, read the real system's logs.

## Reading the real system's logs

pmOS_root starts at sector 999424 of SYSTEM (488 MiB) and is 232 MiB long.

```
adb exec-out 'dd if=/dev/block/mmcblk0p25 bs=1048576 skip=488 count=232' > root-after.img
# in WSL:
mount -t ext4 -o loop,ro,noload root-after.img /root/rootafter
```

`/var/log/dmesg` is written by the `dmesg` OpenRC service.

## Testing the pmOS initramfs in TWRP (same kernel as ours)

Extract the cpio into a tar (WSL, `cpio -idm`), `adb push`, `tar -xf` into `/tmp/pmos`, mount proc, sys and devtmpfs, then `chroot /tmp/pmos /bin/busybox sh -c "/bin/busybox --install -s; …"`. This lets you replay init steps, such as `losetup -P` and `blkid --uuid` for the subpartitions, without rebooting.

## Testing a USB config live in TWRP

Run a script in the background with `setsid sh script &` (`nohup` and `/system/bin/sh` do not exist in TWRP). It switches the gadget, logs everything to `/tmp`, then restores `mtp,adb` after 40 s. Caution: the restore failed once. Be ready to reboot TWRP.

## Isolating kernel and userspace

Mix the pieces with `devices/samsung-a20e/scripts/make-bootimg.py` (`--kernel-from`, `--ramdisk-from`, `--header-from`, `--cmdline-from`):
- our kernel + TWRP ramdisk;
- TWRP kernel + our ramdisk.

That is what proved our kernel was at fault.

## Agents

- Web research: Sonnet, with a brief listing everything already tried.
- Independent review: Opus, with the full timeline. It corrected two biases: we were observing for too short a time, and misinterpreting the frozen screen.

## Building and flashing the BOOT image (since 2026-12-12)

1. In WSL, as root: `sh devices/samsung-a20e/scripts/build-boot.sh`. It builds the kernel and device packages, restores the stock initramfs scripts, applies `initramfs-fixes.sed`, checks that no probe is left, recompresses as xz (1 MiB dictionary) and assembles `local/images/boot-a20e.img`. Nothing extracted from TWRP is needed.
2. `scp` the image and `scripts/flash-boot-on-phone.sh` to the phone, then run `doas sh flash-boot-on-phone.sh /home/user/boot-a20e.img` (password needed). It keeps the previous BOOT as `<image>.previous`, writes, and checks the md5. Then `ssh androidPi1 doas reboot` (no password).
3. If it does not boot: TWRP key combination, then `adb push` the image and `dd` it to `/dev/block/mmcblk0p15`, as in the loop above.

Wait about 2 minutes before judging: the Samsung logo stays up for the whole boot.
