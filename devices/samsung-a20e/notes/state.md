# A20e port state

Updated: 2026-12-04, 22:45.

## What works

- Bootloader unlocked, stock firmware A202FXXU5CWF2 (Android 11, bootloader B:5), KG "checking".
- Official TWRP 3.7.0_9-0 (`devices/samsung-a20e/local/twrp/`, not versioned) installed in RECOVERY. It serves as a workstation: adb root, partition writes, log reading.
- postmarketOS boots all the way to the real system (OpenRC, `sshd` in the default runlevel) with:
  - the **TWRP kernel** (physwizz 4.4.177, binary extracted from the TWRP image, `skip_initramfs` string renamed);
  - our initramfs, with a USB hook rewritten for the Samsung driver (`devices/samsung-a20e/pmaports/device-samsung-a20e/initfs-hook.sh`) and pmOS's generic USB configuration disabled.
- USB networking: the phone's `ncm0` interface has address 172.16.42.1.
- **SSH works (22:01) via WSL**: `usbipd attach --wsl --busid 3-6`, address 172.16.42.2/24 on the `cdc_ncm` interface in WSL, then `ssh user@172.16.42.1`. A root SSH key from WSL (`/root/.ssh/id_ed25519`) is installed on the phone. sshd is up about 3 min 30 after boot.
- **Wi-Fi operational**: NetworkManager, connected to the Freebox with its real MAC (fixed, see pitfalls), address **192.168.1.167**. Hostname **`androidPi1`**, announced over mDNS by avahi: **`ssh androidPi1`** from Windows (alias in `~/.ssh/config` to `androidPi1.local`, Windows key installed). WSL does not resolve mDNS: its `androidPi1` alias points to the IP. VENDOR and EFS mounted read-only via fstab (firmware and MAC). Automatic reconnection checked on 2026-12-05: Wi-Fi radio turned off for 15 s then back on, connection came back by itself and SSH from Windows OK. Profile `autoconnect=yes`, `autoconnect-retries=-1` (NetworkManager's default is 4 attempts, then a new attempt every 5 min). An outage of the box itself is not tested yet.
- **Charge limit active**: `charge-limit` service (`services/charge-limit/`), cuts off at 55%, resumes at 45%, checked every minute.
- **Status screen** (`services/status-screen/`, `status-screen` service): screen off by default, woken by a button, sleeps after 30 s or on the power button. It shows the time, the battery (gauge with the 45–55% band and a 6 h curve), the network, the system (CPU %, memory, disks), temperatures and services. History saved in `/var/lib/status-screen/history.json`. A second, htop-style "Processes" page (per-core gauges, memory and swap, processes sorted by CPU), reached by swiping or with the volume buttons, with a small animation. Sleep: a 30 s timer reset by every touch or button press; in the last 10 seconds, brightness drops and a "Sleep in N s" banner appears; a thin bar at the top shows the remaining time. Power from the phone: a short press on the power button acts on **release** (turns the screen on or off). A 2.5 s long press, or a tap on the ⏻ icon at the bottom right, opens the "Power" menu: Power off / Reboot / Cancel. The menu opens on Cancel and closes by itself after 20 s. Choose by touch, or with volume then power. Settings via the `SCREEN_TIMEOUT`, `SCREEN_DIM_BEFORE`, `SCREEN_BRIGHTNESS`, `SCREEN_DIM_BRIGHTNESS` variables.
- **Screenshot**: `sudo status-screenshot` produces `/var/lib/status-screen/screenshot.png`, `screenshot-2.png` and `screenshot-dim.png` (both pages and the dimming phase) without turning the panel on, to check the rendering remotely.
- Sxmo (X11/dwm) is installed but disabled: judged too bare for the need. `fb-refresh` is disabled, `status-screen` does its own pan.
- **/home on USERDATA**: 23 GB of ext4 (without `orphan_file`, which the 4.4 kernel does not know), mounted via fstab.
- Root filesystem grown to 3.5 GB (`resize2fs`).
- `batt_slate_mode` and `batt_capacity_max` exist in `/sys/class/power_supply/battery/`.

## What does not work yet

- **Ping and SSH from Windows alone**: Samsung's NCM driver rejects Windows frames (`ncm_unwrap_ntb Dropped`). Workaround: WSL (above). Wi-Fi will make USB unnecessary.
- **Slow boot**: the real system reaches the boot runlevel around 190 s (waiting for udev, `v4l_id` killed). The default runlevel, with sshd, comes after.
- **Our own kernel** (faveoled a20e-pmos) almost always hangs before running `/init`. Only one successful boot out of a dozen. Unknown cause. The TWRP kernel does not have this problem.
- Nothing is "clean" yet: the fixes live in the pmbootstrap chroot (init_functions.sh edited by hand, debugging markers). They will have to be moved into the packages.

## Next steps

1. Kernel package based on the physwizz sources (github.com/physwizz/a202R) with the pmOS config, instead of the TWRP binary.
2. **Remove the debugging probe from the BOOT image**: it survives boot and uses CPU. Move the initramfs fixes into `device-samsung-a20e` (USB hook, generic USB configuration disabled, `--direct-io=off`), remove the debugging markers.
3. Speed up boot (udev settle, v4l).
4. Status screen: check wake-up by touch and by the volume buttons.
5. Check that a full reboot brings Wi-Fi and SSH back on its own.
