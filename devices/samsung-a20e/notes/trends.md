# General lessons (beyond the A20e)

1. **Get a workstation on the phone before anything else.** Without TWRP, each attempt cost a trip to Download mode and gave no log at all. With TWRP and adb: partitions written in 30 s, logs readable, tests in a chroot.
2. **Never debug blind for more than two attempts.** The first six attempts had no feedback at all, and cost the most time. Set up a probe (markers written to a free partition) at the first failure.
3. **Change one piece at a time, and cross-test.** Hybrid images (kernel A + ramdisk B) settled in two attempts what config variants had not settled in six.
4. **Take the kernel known to boot** (TWRP's or a ROM's) as the reference. A "community" kernel marked "booting: yes" on the wiki is no guarantee: for the A20e, the page says "flashing: N", and nobody documented their method.
5. **Check what is actually written** to the partition (md5 read back), especially after a sparse flash. Prefer `dd` from recovery.
6. **Samsung kernels have their own drivers** (composite USB gadget, sec_debug, decon). pmOS generic code assumes mainline behavior. Read the driver code rather than guess.
7. **A frozen or black screen is not a diagnosis.** Judge by USB and logs, and wait long enough (the first pmOS boot can take several minutes).
8. **Windows is a bad host for USB networking with Samsung gadgets**: RNDIS fails, NCM is rejected. Plan for Linux (WSL + usbipd).
9. **The pmOS edge branch changes fast** (zstd by default, `--direct-io`). These changes break old downstream 4.4 kernels. Read the nura.eco announcements before rebuilding.
10. **A driver waiting for a missing firmware can cost minutes.** Look at the kernel log for 60 s gaps (`Falling back to user helper`) and lower `/sys/class/firmware/timeout` instead of hunting for the firmware.
11. **Verify what a flash wrote with a fast read-back** (`head -c N dev | md5sum`), never byte by byte.
12. **The config of a kernel that boots (`/proc/config.gz`) plus the closest public tree is often enough** to rebuild it, even without its exact sources.
