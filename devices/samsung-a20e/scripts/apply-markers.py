"""Temporary debug: insert stage markers and a background log writer into
the pmOS initramfs init.sh.

dbg_mark appends "stage + uptime" to /dbg.txt. A background loop, started
right after /proc, /sys and /dev are mounted, waits for the raw cache
partition and copies markers, the init log and dmesg to it every second,
so TWRP can show how far the boot got even if init hangs later.
"""
import sys

path = sys.argv[1]
src = open(path).read()
if "dbg_mark()" in src:
    sys.exit("markers already present")

func = r'''
dbg_mark() {
	echo "MARK $1 $(cat /proc/uptime 2>/dev/null)" >> /dbg.txt
	echo "MARK $1" > /dev/kmsg 2>/dev/null
}

dbg_writer() {
	(
		cache=""
		while true; do
			if [ -z "$cache" ]; then
				for d in /sys/class/block/mmcblk0p*; do
					grep -q "PARTNAME=cache" "$d/uevent" 2>/dev/null || continue
					cache="/dev/$(basename "$d")"
					[ -b "$cache" ] || mknod "$cache" b "$(sed -n 's/MAJOR=//p' "$d/uevent")" "$(sed -n 's/MINOR=//p' "$d/uevent")"
				done
			fi
			if [ -n "$cache" ]; then
				{
					echo "== WRITER uptime $(cat /proc/uptime) cache=$cache"
					cat /dbg.txt
					echo "== PS"; ps
					echo "== ANDROID_USB"; cat /sys/class/android_usb/android0/functions /sys/class/android_usb/android0/state 2>&1
					echo "== UDC"; ls /sys/class/udc 2>&1; cat /sys/kernel/config/usb_gadget/g1/UDC 2>&1
					echo "== NET"; ifconfig -a 2>&1
					echo "== INIT LOG"; cat /pmOS_init.log 2>&1
					echo "== DMESG"; dmesg
				} > /dbg_dump.txt 2>&1
				dd if=/dbg_dump.txt of="$cache" bs=4096 conv=notrunc 2>/dev/null
				sync
			fi
			sleep 1
		done
	) &
}
'''
anchor = ". ./init_functions.sh\n"
assert anchor in src
src = src.replace(anchor, anchor + func, 1)

lines = src.split("\n")
i = lines.index("mount_proc_sys_dev")
lines.insert(i + 1, "dbg_writer")
steps = ["mount_proc_sys_dev", "setup_log", "setup_firmware_path", "setup_mdev",
         "load_modules /lib/modules/initramfs.load", "setup_usb_network", "start_unudhcpd",
         "setup_framebuffer", "mount_subpartitions", "wait_boot_partition",
         "mount_boot_partition /boot", "extract_initramfs_extra /boot/initramfs-extra"]
for step in steps:
    idx = [n for n, l in enumerate(lines) if l.strip() == step][0]
    indent = lines[idx][: len(lines[idx]) - len(lines[idx].lstrip())]
    lines.insert(idx, f'{indent}dbg_mark "before {step.split()[0]}"')
    lines.insert(idx + 2, f'{indent}dbg_mark "after {step.split()[0]}"')
open(path, "w").write("\n".join(lines))
print("inserted markers for", len(steps), "steps")
