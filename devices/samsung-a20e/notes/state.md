# A20e port state

Updated: 2026-12-12, 22:00.

## What works

- Bootloader unlocked, stock firmware A202FXXU5CWF2 (Android 11, bootloader B:5), KG "checking".
- Official TWRP 3.7.0_9-0 (`devices/samsung-a20e/local/twrp/`, not versioned) installed in RECOVERY. It serves as a workstation: adb root, partition writes, log reading.
- postmarketOS boots all the way to the real system (OpenRC, `sshd` in the default runlevel) with:
  - a **kernel built from sources** (`pmaports/linux-samsung-a20e`: physwizz's A202F tree, gcc6, with the TWRP kernel's config and three small build fixes), since 2026-12-12;
  - the stock pmOS initramfs plus two fixes (generic USB setup skipped, `--direct-io=off`, in `scripts/initramfs-fixes.sed`) and the device package's hook (`pmaports/device-samsung-a20e/initfs-hook.sh`: Samsung USB gadget, firmware timeout). **No debugging probe** since 2026-12-12.
  - The BOOT image is built in one command by `scripts/build-boot.sh` (WSL), written to the phone with `scripts/flash-boot-on-phone.sh` (see methods.md).
- USB networking (fallback if Wi-Fi fails, not retested since 2026-12-04): the phone's `ncm0` interface has address 172.16.42.1. From WSL: `usbipd attach --wsl --busid <BUSID>`, address 172.16.42.2/24 on the `cdc_ncm` interface, then `ssh user@172.16.42.1`.
- `ssh root@192.168.1.165` with the WSL key is refused (seen on 2026-12-12, not investigated). Root work goes through `doas` with the password.
- **Wi-Fi operational**: NetworkManager, connected to the Freebox with its real MAC (fixed, see pitfalls), static address **192.168.1.165** (set in NetworkManager on 2026-12-05 for the mail hub; it used to be 192.168.1.167 by DHCP). Hostname **`androidPi1`**, announced over mDNS by avahi: **`ssh androidPi1`** from Windows (alias in `~/.ssh/config` to `androidPi1.local`, Windows key installed). WSL does not resolve mDNS: its `androidPi1` alias points to the IP. VENDOR and EFS mounted read-only via fstab (firmware and MAC). Automatic reconnection checked on 2026-12-05: Wi-Fi radio turned off for 15 s then back on, connection came back by itself and SSH from Windows OK. Profile `autoconnect=yes`, `autoconnect-retries=-1` (NetworkManager's default is 4 attempts, then a new attempt every 5 min). An outage of the box itself is not tested yet.
- **Remote reboot without a password**: `ssh androidPi1 doas reboot` (rule in `/etc/doas.d/reboot.conf`, reboot only). Every other root command, `poweroff` included, asks for the password. A full reboot (2026-12-05) brought Wi-Fi and SSH back on their own.
- **Mail hub** (2026-12-05, installed by a separate project): caddy, ntfy and the hub services in the default runlevel. Data and config live in `/home/mailhub/`, symlinked from `/etc` and `/var/lib`. After a root filesystem reinstall, replay it with `sudo sh /var/lib/hub-deploy/repo/deploy/phone/bootstrap.sh`, then set the static IP again by hand (not in the bootstrap). Its accounts are members of `aid_inet` (GID 3003).
- **Charge limit active**: `charge-limit` service (`services/charge-limit/`), cuts off at 55%, resumes at 45%, checked every minute.
- **Status screen** (`services/status-screen/`, `status-screen` service; **the Rust binary since 2026-12-12**, three pages (home, processes, Pulse) in one visual style, gauges and graphs animated at 30 fps, figures redrawn every second, pages following the finger, top strip left empty, Python script kept on the phone as `/usr/local/bin/status-screen.py` to go back; touch used by Clément with this binary, physical buttons not rechecked; 3.3 MB of memory and no CPU time with the panel off, against about 30 MB for the Python one): screen off by default, woken by a button, sleeps after 60 s or on the power button. The home page shows a large clock, processor, memory and disks as rings, the battery as a liquid tank with the 45–55% limits and a 6 h curve, the network with its traffic over 5 min, processor use and heat over 6 h, temperatures and services. History saved in `/var/lib/status-screen/history.json`. A second, htop-style "Processes" page (a column of cells per core, memory and swap, processes ranked by CPU every 3 s with a live bar each, frame rate in large figures), reached by swiping or with the volume buttons. A third, "Pulse" page (a ring of one sector per core, processor and network curves over 5 min, battery, temperatures, 6 h of processor heat). The 5 min curves are recorded once a second even with the panel off (lost on a restart of the service). Sleep: a 60 s timer reset by every touch or button press; in the last 10 seconds, brightness drops and a "Sleep in N s" banner appears; a thin bar at the top shows the remaining time. Power from the phone: a short press on the power button acts on **release** (turns the screen on or off). A 2.5 s long press, or a tap on the ⏻ icon at the bottom right, opens the "Power" menu: Power off / Reboot / Cancel. The menu opens on Cancel and closes by itself after 20 s. Choose by touch, or with volume then power. Settings via the `SCREEN_TIMEOUT`, `SCREEN_DIM_BEFORE`, `SCREEN_BRIGHTNESS`, `SCREEN_DIM_BRIGHTNESS` variables.
- **Screenshot**: `sudo status-screenshot` produces `/var/lib/status-screen/screenshot.png`, `screenshot-2.png` and `screenshot-dim.png` (both pages and the dimming phase) without turning the panel on, to check the rendering remotely.
- Sxmo (X11/dwm) is installed but disabled: judged too bare for the need. `fb-refresh` is disabled, `status-screen` does its own pan.
- **/home on USERDATA**: 23 GB of ext4 (without `orphan_file`, which the 4.4 kernel does not know), mounted via fstab.
- Root filesystem grown to 3.5 GB (`resize2fs`).
- `batt_slate_mode` and `batt_capacity_max` exist in `/sys/class/power_supply/battery/`.

## What does not work yet

- **Ping and SSH from Windows alone**: Samsung's NCM driver rejects Windows frames (`ncm_unwrap_ntb Dropped`). Workaround: WSL (above). Wi-Fi makes USB unnecessary in normal use.
- **Boot time** (fixed 2026-12-12): SSH answers about 50 to 75 s after the reboot command, instead of 3 min 40. The 180 s were the MFC video codec asking three times, 60 s each, for a firmware that does not exist (see pitfalls). The Samsung logo stays on screen for that whole time, it is not a loop.
- **pmbootstrap's own `boot.img` is not usable**: a device package cannot carry the initramfs fixes (mkinitfs picks at random between two files with the same destination) and the gzip initramfs does not fit. Only `scripts/build-boot.sh` produces a flashable image.
- `iio-sensor-proxy`, `modemmanager` and `bluetooth` show as failed (unused here; not checked whether they already failed with the TWRP kernel).

## Next steps

1. ~~Kernel package based on the physwizz sources instead of the TWRP binary.~~ Done on 2026-12-12; Clément checked the status screen on the new kernel (buttons and touch work as before).
2. ~~Remove the debugging probe from the BOOT image.~~ Done on 2026-12-12 (root filesystem untouched, so the mail hub did not need a replay).
3. ~~Speed up boot.~~ Done on 2026-12-12 (firmware timeout 1 s in the hook).
4. ~~Status screen: wake-up by touch and by the volume buttons.~~ Checked by Clément on 2026-12-12: Power, volume and touch all work.
5. ~~Full reboot brings Wi-Fi and SSH back.~~ Done on 2026-12-05 and again on 2026-12-12.
