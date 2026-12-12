# Pitfalls encountered on the A20e

Format: symptom → cause → workaround. Confidence in parentheses when the cause is not proven.

## Flashing and Download mode

- **Heimdall in WSL (usbipd): timeouts in Download mode.** → Download mode does not handle the USB/IP relay well. → Heimdall built for Windows (`tools/heimdall.exe`, not versioned) + WinUSB driver via Zadig on "Gadget Serial" 04E8:685D.
- **Partition names.** → The A20e PIT writes them in UPPERCASE: BOOT, RECOVERY, SYSTEM, VBMETA, DTB, DTBO, CACHE, USERDATA. → Use them as is with Heimdall.
- **Heimdall rejects a file as "too big" even though it fits.** → Faulty Heimdall size check. → `--skip-size-check`.
- **Raw transfer of SYSTEM failing at the end of the session.** → The bootloader wants a sparse image. → `img2simg`, `deviceinfo_flash_sparse="true"`.
- **"SYSTEM: error validating footer".** → AVB active. → Flash VBMETA with an AVB flags=2 image (`devices/samsung-a20e/scripts/make-vbmeta-disabled.py`).
- **Turquoise screen "An error has occurred while updating".** → Heimdall session not closed properly. → Redo a small clean flash (BOOT only).
- **"Failed to send handshake".** → An `adb` running in the background interferes, and one failed handshake blocks the following ones. → `adb kill-server`, then re-enter Download mode (replugging is not enough).
- **Sparse flashing of SYSTEM corrupts the image**: the first MB of SYSTEM (the GPT) and the first MB of the pmOS_root partition were zeroed, the rest identical. (Exact cause unknown, confidence 6 that it is the bootloader's sparse handling.) → **Write SYSTEM from TWRP** (`adb push` of the raw image then `dd`), and check the md5.

## Boot

- **Boot loop right after the "bootloader unlocked" warning.** → The Samsung DTB passes `skip_initramfs` on the command line (Android system-as-root boot): the kernel ignores the initramfs, tries to mount SYSTEM and panics. → Neutralize `skip_initramfs` in `init/initramfs.c` (already done in faveoled's pmOS commit), or rename the string in a binary.
- **Screen frozen on the "not running Samsung official software" warning.** → Does not prove the phone is stuck: the kernel keeps the bootloader's image until userspace opens the framebuffer, which happens late. → Judge by USB and logs, and wait at least 3 to 4 minutes.
- **Our kernel (faveoled a20e-pmos, gcc6) almost never runs `/init`**, whether the initramfs is ours or TWRP's. The TWRP kernel (physwizz) boots every time. (Unknown cause.) → Use the physwizz kernel.
- **BOOT or RECOVERY: same behavior.** The partition is not the issue.
- **The bootloader ignores the load addresses in the header.** The header version (v0 or v1) does not matter either.
- **BOOT is 36 MiB.** The physwizz kernel (30 MB) plus the gzip pmOS initramfs does not fit. → Recompress the initramfs as xz (5.7 MB): the physwizz kernel has `CONFIG_RD_XZ`.
- **zstd.** The 4.4 kernel cannot decompress a zstd initramfs, the mkinitfs default since October 2026. → `deviceinfo_initfs_compression="gzip"`.
- **TWRP restarts by itself at boot.** → An `adb reboot recovery` left "boot-recovery" in MISC (p14), and a non-TWRP image in RECOVERY does not clear it. → Boot TWRP once, it clears the instruction.
- **Pressing Volume up while pmOS boots** sends it to the debug shell (`check_keys`), with a USB log disk.

- **Boot loop right after flashing a new initramfs.** → The xz initramfs was compressed with `xz -9` (64 MiB dictionary): the kernel allocates the dictionary while unpacking and fails very early. → `--lzma2=preset=9e,dict=1MiB` (what the working image used). Check with `xz -lvv`.
- **Samsung logo for about 75 s, then black screen.** Not a loop: the screen is turned off by `screen-off.start` once booted. A real loop shows the logo restarting every few seconds.
- **Boot stuck for about 180 s in udev.** → The `s5p-mfc` video codec (`/dev/video6..9`) requests the firmware `mfc` every time `v4l_id` opens it, falls back to the userspace helper (nothing answers) and waits `/sys/class/firmware/timeout` = 60 s, three times. → `echo 1 > /sys/class/firmware/timeout` in the initramfs hook (global, survives switch_root). The MFC itself stays unusable (no firmware), which is fine here.

## USB networking

- **`Couldn't write UDC` (-22) and `bind fails: -19`.** → The Samsung composite driver (`CONFIG_USB_ANDROID_SAMSUNG_COMPOSITE`) only binds the functions chosen in `/sys/class/android_usb/android0/functions`. That choice must be made **before** writing the UDC. pmOS generic code writes the UDC first, fails, and leaves the gadget in an unrecoverable state. → Disable the generic `setup_usb_network` and build the gadget in the hook, in TWRP's order: link `ncm.usb0` into `c.1`, `echo ncm > android0/functions`, write the UDC, then `echo 1 > android0/enable`.
- **Samsung function names**: `ncm` (not `cdc_network`), `rndis`, `acm`, `adb`/`mtp` (ffs). These are what must be written to `android0/functions`.
- **Windows: RNDIS fails (code 10).** NCM is recognized, but **Samsung's NCM driver rejects Windows frames** (`usb:ncm_unwrap_ntb Dropped`): no ARP, no ping. → Go through Linux (WSL + usbipd, `cdc_ncm`). To be confirmed.
- **The WSL kernel has no `rndis_host`.** So RNDIS cannot be used in WSL.
- **Windows gets no address over DHCP** (APIPA address 169.254.x). → Static address 172.16.42.2/24 on the adapter, as admin.

## Wi-Fi (Samsung SCSC chip, wlbt driver)

- **No Wi-Fi tool with the `none` interface**: no nmcli, no wpa_supplicant, no iw. The phone has no Internet access to install them. → `apk fetch -R` in pmbootstrap's rootfs chroot (WSL), `scp`, then `apk add --no-network *.apk` on the phone. Packages: networkmanager, -cli, -wifi, -openrc, wpa_supplicant(-openrc), iw, **dbus + dbus-openrc** (otherwise "networkmanager needs service(s) dbus").
- **`fw_init() failed (-2)`, "WLBT fw base dir is not found", "/vendor not mounted yet".** → The physwizz kernel driver looks for the `mx140.bin` firmware in `/vendor/etc/wifi` (Android's VENDOR partition, still present). → Mount VENDOR read-only on `/vendor` (fstab).
- **MAC address** read from `/efs/wifi/.mac.info`. → Mount the EFS partition read-only on `/efs` (fstab). Never write to it: it holds the IMEI and calibration data.
- **`ping` refused for the user** ("can't create raw socket"): normal, it needs root.
- **The IP changes at every boot** (192.168.1.78, then .115). The driver does load the real MAC (`xx:xx:xx:xx:xx:xx`, masked here), but NetworkManager replaces it with a random MAC (`0e:…`, "locally administered" bit). The Freebox therefore sees a new device. → `/etc/NetworkManager/conf.d/00-fixed-mac.conf` (`wifi.cloned-mac-address=permanent`, `wifi.scan-rand-mac-address=no`) and `nmcli connection modify … 802-11-wireless.cloned-mac-address permanent`. To find the lost phone: ping sweep of the /24, then test port 22 on the machines unknown to ARP.
- **`socket() failed: Permission denied` for a non-root service** (avahi). The Samsung kernel has `CONFIG_ANDROID_PARANOID_NETWORK`: only root and group **GID 3003** (Android's `inet`) can open a socket. → Group `aid_inet:x:3003:` created, with the service account as a member (busybox's `addgroup avahi aid_inet` did not add the member; I edited `/etc/group` directly). To do for any future daemon that drops root.

## Access and screen

- **The screen keeps the bootloader warning forever** (no graphical console). → `echo 0 > /sys/class/backlight/panel/brightness` and `echo 1 > /sys/class/graphics/fb0/blank`, at boot via `/etc/local.d/screen-off.start` (`local` service).
- **Root**: `sudo` (not doas). Over non-interactive SSH: `sudo -S -p ''` with the password on standard input.
- **WSL DNS broken** ("Temporary failure resolving"): `/etc/resolv.conf` → `nameserver 1.1.1.1`, to redo after a WSL restart.

## Screen (decon, framebuffer)

- **Writing to `/dev/fb0` changes nothing on screen.** → Samsung's decon driver only pushes the image to the panel on `FBIOPAN_DISPLAY`. → `fb-refresh` service (`services/fb-refresh/`) that pans every 50 ms when the screen is not blanked. Pixel format: 32 bits, bytes R, G, B, A (`0000ffff` gives blue).
- **No usable DRM or GPU**: no Phosh, no Plasma, no Sxmo/sway (Wayland). Only X11 with `xf86-video-fbdev` can work: Sxmo "de-dwm".
- **`echo 0 > /sys/class/graphics/fb0/blank`** turns the panel back on (`hx83102d_init` log), but the screen stays black until a pan is done.

## Graphical interface (Sxmo X11)

- **tinydm stops immediately**: its `autologin` opens a TTY, "open tty failed: No such device or address". This kernel has no usable VT console. → Start the session without autologin: `su -l user -c tinydm-run-session` (still to be turned into a boot service).
- **"Only console users are allowed to run the X server"** (Xorg.wrap). → `/etc/X11/Xwrapper.config`: `allowed_users=anybody`, `needs_root_rights=yes`.
- **Xorg fbdev**: `/etc/X11/xorg.conf.d/10-fbdev.conf` (Driver fbdev, `/dev/fb0`, ShadowFB). The display only appears thanks to the `fb-refresh` service.
- **Sxmo shows** wallpaper and bar (22:28). "No deviceprofile found samsung,armv8": a Sxmo device profile is missing (buttons, rotation, touch).
- **Sxmo is deliberately minimalist** (menus via volume buttons, gestures). Phosh and Plasma are impossible without GPU or DRM.

- **Sxmo installs passwordless doas rules** for the `wheel` group in `/etc/doas.d/50-sxmo.conf` (poweroff, reboot, rtcwake, writes to `/sys/power/*`, modem and Bluetooth services), and `user` is in `wheel`. → The two poweroff rules (`cmd poweroff` and `cmd busybox args poweroff`) were removed on 2026-12-05, backup in `/root/50-sxmo.conf.bak`. Test a rule as `user` without side effects with `doas -n reboot --help` (busybox prints its usage). `doas -C` run as root checks the rule for root, not for `user`.

## Home-made status screen

- **Load average useless**: about 20 at idle, because of Samsung kernel threads in D state. → Measure CPU usage by differences on `/proc/stat`.
- **Sensors**: `/sys/class/thermal/thermal_zone*` (types BIG, LITTLE, G3D, ac, battery), `/proc/net/wireless` (quality out of 70), `battery/current_now` in mA and `voltage_now` in µV.
- **Inputs**: `gpio_keys` (power = 116, volume) and `sec_touchscreen`. Ignore key releases and EV_SYN, otherwise the screen turns back on right after the press that turns it off. elogind already has `HandlePowerKey=ignore`.
- **`pkill -f pattern` over SSH with sudo** also kills its own command if it contains the pattern. Use a PID file (`/run/status-screen.pid`).
- **`status-screenshot` returns as soon as `screenshot.png` is written**; `screenshot-2.png`, `-dim.png` and `-menu.png` land about a second later. Copying right away picks up the previous run's files. → Wait a couple of seconds, or check the timestamps, before copying.

- **"Processes" page (htop style)**: swipe horizontally, or volume up/down, to change page. The gesture is read from `sec_touchscreen` (ABS_MT_POSITION_X, end of contact = TRACKING_ID -1 or BTN_TOUCH 0), with a scale taken from `EVIOCGABS`.
- **Ghost processes after debugging**: the initramfs probe (`busybox ash /init`, not PID 1) survives switch_root and writes to CACHE every second (75% CPU), and a `dd` to `/dev/fb0` started without pan was running at 140% CPU. → Always remove probes from final boot images. Writing to fb0 with `dd` is a no-go: use mmap and pan.

- **Short press versus long press**: acting on press (value 1) prevents any long press, since the screen would turn off before the menu shows up. → Record the press time, open the menu once 2.5 s have elapsed while the button is held, and only handle the short press on release (value 0). Ignore autorepeat (value 2).

## Storage

- **USERDATA (p32, 23.8 GB)** formatted as ext4 for /home. `mkfs.ext4 -O ^orphan_file`: the 4.4 kernel rejects the orphan_file feature.

## Packages

- **A device package cannot reliably override a file of postmarketos-initramfs.** Two file lists in `/usr/share/mkinitfs/files/` mapping to the same destination (`/init_functions.sh`) both end up in the cpio, and the winner is random (3 builds out of 8 had the fix). → Apply the fixes to the unpacked initramfs in `scripts/build-boot.sh`. If a patched file is ever appended as a second cpio instead, note the kernel overwrites files in place without truncating (untested here), so a patched file must not get shorter.

- **Root filesystem not grown**: the pmOS_root partition was indeed extended to 3.6 GB inside SYSTEM at first boot, but not the ext4 (218 MB, 97% full after Python). → `apk add e2fsprogs-extra` then `resize2fs /dev/loop0p2`, online.
- **"UNTRUSTED signature" on pmOS packages copied by hand**: the Nura mirror signs each package with `pmos@local-…` keys missing from the keyring. The signed APKINDEX is what counts. → Do not copy .apk files: give the phone Internet access (Wi-Fi) and run `apk update && apk add` normally. Do not use `--allow-untrusted`.
- **`apk fetch` in the pmbootstrap chroot** reuses the .apk files from the shared cache. Handy for Alpine packages, but they fail signature verification once separated from their index.

## Flashing from the running phone

- **Verifying a partition with `dd bs=1 count=N` takes minutes** (36 million reads) and prints nothing, which looks like a frozen script and invites closing the window. → `head -c N /dev/mmcblk0p15 | md5sum`.
- **BOOT (p15) can be written from the phone itself** as root (`doas sh scripts/flash-boot-on-phone.sh image`): no Download mode and no TWRP needed. If the image does not boot, TWRP is still reachable (RECOVERY is a separate partition): Volume down + Power until off, then Volume up + Power.
- `PARTNAME` in `/sys/class/block/mmcblk0p15/uevent` is lowercase (`boot`).

## Logs and diagnostics

- **pstore never contains the kernel log.** The DT ramoops area is only 32 KB, pmsg only. `/proc/last_kmsg` is missing in TWRP, and `sec_debug_save_last_kmsg` answers "no data" at the "low" debug level. → Do not count on it.
- **A forced reset (Volume down + Power) does not clear all of RAM** (pmsg survives), but does not keep a kernel log either.
- **Markers written too early**: before the eMMC is enumerated, `/sys/class/block/mmcblk0p*` does not exist. → Write to a file in RAM, and let a background process copy it to CACHE when the partition appears.
- **TWRP mount rejects `-o loop,offset`** on a partition. → Retrieve the region with `adb exec-out dd …` and mount it in WSL (`-o loop,ro,noload`).
- **Ubuntu's `sh -n` (dash) rejects `init_functions.sh`** (`exec > >(…)`). That is expected: the script targets busybox ash.

## Building the physwizz kernel

- **`recursive inclusion detected` in `fs/sdcardfs//Kconfig`.** → `ANDROID_MAJOR_VERSION` and `PLATFORM_VERSION` must be set (the tree's `build_kernel.sh` exports them: `r` and `11`).
- **`multiple definition of yylloc` in `scripts/dtc`.** → GCC 10+ host compiler. → Declare it `extern` in the lexer.
- **`unknown field 'read_hrtime'` (rtc-s2mpu08), `CONN_GADGET_IOCTL_* undeclared`.** → The public tree is not the exact source of the TWRP kernel: two drivers do not build with its config. Both fixed by `sed` in the APKBUILD. `make -k` lists all such errors in one pass.
