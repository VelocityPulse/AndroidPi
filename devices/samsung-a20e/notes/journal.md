# A20e attempt log

## 2026-12-02

- Tooling installed (WSL, pmbootstrap 3.13.0 from the Nura forge, kpartx).
- Bootloader unlocked.
- faveoled a20e-pmos kernel built: the ACPM firmware had to be copied into the output folder.

## 2026-12-04

| # | Attempt | Result | Lesson |
|---|---|---|---|
| 1 | pmOS boot.img (v0, zstd) in BOOT, sparse rootfs in SYSTEM | Loop, no USB | — |
| 2 | Header v1, KASLR off, stock kernel, gzip, built-in initramfs | Loop every time | `skip_initramfs` in the DTB (found at attempt 3) |
| 3 | Our kernel with `skip_initramfs` neutralized | Nothing in 60 s | — |
| 4 | + `--direct-io=off`, `panic=0` | Frozen on the warning | Frozen ≠ crashed (see pitfalls.md) |
| 5 | Official TWRP in RECOVERY | Works | adb workstation |
| 6 | Reading SYSTEM from TWRP | GPT (1st MB) zeroed | Sparse flashing unreliable |
| 7 | Our kernel, GPT restored | **USB "POSTMARKETOS" seen once** | Only success of our kernel |
| 8 | + probe after USB | Frozen, nothing written | — |
| 9 | TWRP kernel + our ramdisk, BOOT | Loop, KPON | The TWRP kernel obeys `skip_initramfs` |
| 10 | TWRP kernel, `skip_initramfs` string renamed | Frozen, nothing written (probe too late) | — |
| 11 | Our kernel + markers from the very start | Nothing written, even with a background writer (validated in TWRP) | /init does not run with our kernel |
| 12 | Our kernel + pmOS ramdisk in RECOVERY | Frozen | BOOT or RECOVERY, same thing |
| 13 | Our kernel + TWRP ramdisk | TWRP does not boot | Our kernel is at fault |
| 14 | **TWRP kernel + our ramdisk + markers** | **/init runs, stage 2 reached** | Culprits: our kernel, then USB and subpartitions |
| 15 | Subpartition diagnosis in TWRP | `pmOS_root` unreadable: 1st MB zeroed | SYSTEM rewritten in full from TWRP, md5 OK |
| 16 | "TWRP-like" USB hook, generic code active | UDC -22, empty functions | The generic failure leaves an unrecoverable state |
| 17 | Live NCM test in TWRP | Windows sees UsbNcm "Up" | The sequence is right |
| 18 | Generic USB configuration disabled + full hook | **`ncm0` 172.16.42.1, switch_root, real system up to 190 s+** | Windows: NCM frames rejected (`ncm_unwrap_ntb Dropped`) |
| 19 | Phone passed to WSL (usbipd, `cdc_ncm`) | **Ping OK, SSH OK at 22:01** (sshd up at 21:57, boot at 21:53) | Windows is the problem, not the phone |
| 20 | NetworkManager installed offline, VENDOR and EFS mounted | **Wi-Fi connected (192.168.1.78), SSH from Windows over Wi-Fi** | The Wi-Fi firmware comes from Android's VENDOR partition |
| 21 | Charge limit, fb-refresh, root grown, Sxmo dwm via apk over Wi-Fi | **Sxmo displayed** (wallpaper and elements) | Screen = pan required; no VT, so no autologin |
| 22 | Home-made status screen (Python + Pillow, direct pan), screenshots, /home on USERDATA | **Status screen v2 validated by screenshot, /home = 22 GB free** | A remote screenshot allows iterating on the UI without the phone in hand |
| 23 | Renamed to androidPi1, Wi-Fi MAC fixed, avahi (mDNS) | **`ssh androidPi1` from Windows**, no IP needed | IP lost after reboot because of the random MAC; paranoid network kernel (GID 3003) |

Opus review (after attempt 14): watch USB longer, do not interpret the frozen screen, do not mix RNDIS and NCM.

## 2026-12-12

| # | Attempt | Result | Lesson |
|---|---|---|---|
| 24 | Clean BOOT image (stock initramfs + 2 fixes, no probe), xz with the default 64 MiB dictionary, flashed from the phone | **Boot loop** | The kernel cannot allocate a 64 MiB xz dictionary at unpack time |
| 25 | Same, dictionary 1 MiB, flashed from TWRP | Boots, probe gone, CPU idle 84 % | |
| 26 | + `firmware/timeout` = 1 in the hook, patch applied by the build script, flashed from the phone | **SSH back in about 75 s** (was 220 s), Wi-Fi, mail hub, status screen up | The 180 s were three 60 s waits for the MFC firmware |
| 27 | Wake-up checks | Power, volume and touch wake the status screen (Clément) | |
| 28 | Kernel built from physwizz's `a202R` tree with the running config: 3 build fixes (dtc `yylloc`, RTC `read_hrtime`, conn_gadget `__ANDROID__`) plus two Android version variables | **Boots, SSH in 49 s**, Wi-Fi, charge limit, sensors, mail hub | The TWRP binary is no longer needed |
