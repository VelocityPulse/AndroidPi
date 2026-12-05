# Conclusions of the discussions (December 1, 2026)

Summary of the "Android Pi" project conversation and of the two research rounds carried out. Confidence scores are the ones given at research time.

## 1. Why leave Android

- A stock Samsung or Huawei Android, with Google services and the manufacturer's skin, will never be clean: even after removing apps via `adb`, part of it remains and connects to their servers. Clément was right on this point.
- LineageOS without Google services is a clean middle ground, but it is still Android. Clément wants to leave Android, so it is a fallback, not the plan.
- The real gain of native Linux: real services (OpenRC), no app killed in the background, no telemetry.

## 2. postmarketOS (Nura), in practice

- Alpine-based Linux distribution, installed in place of Android. SSH, `apk`, services, graphical interface only if you want one.
- Renamed **Nura** in September 2026 (postmarketos.org redirects to nura.eco; confidence 8, announcement not read).
- Two kernel families:
  - **mainline**: the official Linux kernel, clean and up to date. Wi-Fi, screen and charging often work, not always.
  - **downstream**: the manufacturer's old Android kernel. Boots, but GPU and sometimes Wi-Fi are missing.
- Device categories: main (very few, reliable), community (usable, volunteers), testing (no guarantee), downstream, archived. For a headless SSH server, testing is often enough (only Wi-Fi and SSH are needed).
- **Port** = adaptation of the OS to a specific model (hardware description + kernel). An "experimental" port boots but some parts are not wired up.
- Why so few usable ports: no chip documentation (especially MediaTek), closed drivers tied to the Android kernel, manufacturer code never merged into the official kernel, volunteer work. Progress happens at the chip level: every model with a well-supported chip benefits. To judge a port: date of last update and number of contributors.
- OS and interface are separate: Phosh, Sxmo or nothing are just packages, which can be added or removed with `apk` without reinstalling. Phosh at idle takes a few hundred MB of RAM (confidence 5), i.e. a quarter or a third of an old phone with 1-2 GB. On the server, an interface costs RAM and heat, and heat damages the battery.

## 3. Installing on Samsung (confidence 7)

1. Developer options, then "OEM unlocking" if the option exists (often missing before 2016). Download mode: Volume down + Home/Bixby + Power.
2. On a Linux PC: `pmbootstrap init` (model, interface `none`, SSH enabled), then `pmbootstrap install`.
3. `pmbootstrap flasher flash_rootfs`, then `flash_kernel` (Heimdall, free equivalent of Odin). Some models go through TWRP and `adb sideload` instead: the model's wiki page says so.
4. Plug in over USB: the phone shows up as a network adapter, `ssh user@172.16.42.1`. Configure Wi-Fi with `nmcli`.

The Samsung bootloader stays in place (it boots the kernel). Everything else, Android included, disappears.

## 4. The charging risk

- Swelling of batteries kept plugged in continuously for years is well documented (consistent testimonies, including 3 swollen batteries out of 3).
- No universal setting: everything depends on the model's driver.
- **Smart plug: refused by Clément.** The limit must be in software.
- Counter-intuitive finding: on old Samsung phones, the **downstream kernel** is better equipped than mainline.
  - downstream (`sec_battery`): `batt_slate_mode` cuts off/restores charging, S III to S10 generation (confidence 8). `batt_full_capacity` (cap in %) on 2019+ kernels. `store_mode` caps around 60-70% but can only be disabled by rebooting.
  - mainline (rt5033, max77693, max14577, max8997…): no switch or threshold. Only lever: end-of-charge voltage in the device tree (3.8 V ≈ 40-50%), recompiled at every update, and the charger gets stuck if the battery is already above it.
- Samsung phones best supported in mainline: Galaxy A3/A5/E7 2015, S4 mini VE, S III, Tab 2/Tab A, in community according to a 2024 list (confidence 7).
- Chosen plan: a service running in a loop, cut off at 55%, resume at 45%. A loop rather than a one-time write, because the setting is lost on reboot and can be reset when the charger is replugged.
- Removing the battery: not recommended (bootloader that refuses to boot, thermistor to hack around). An already swollen battery must not stay plugged in.

## 5. Huawei

- Unlock codes discontinued by Huawei in July 2018. Clément has none.
- Without opening the phone: paid USB service (DC-Unlocker) on some old Kirin chips, sometimes after a firmware downgrade (confidence 5).
- By opening the phone: **PotatoNV**, a free tool, exploits a Kirin recovery mode via a test point on the motherboard, Kirin 620 to 960 (confidence 7). The back is often glued: hair dryer and guitar pick.
- Kirin 970 and later: no known way.
- Even unlocked, very few postmarketOS ports. AI can help identify the chip, find the test point, guide live, write a port and the charging service. The screwdriver stays with Clément.

## 6. CMF Phone 1 (reserve)

- Unofficial postmarketOS port in testing, patched 6.18 kernel. Tests from September 12, 2026: SSH over USB and touch OK, Wi-Fi does not associate, software rendering without GPU, battery read but no charge limit. Not mature.
- Personal project on mainline Linux 7.2, a single device, not cross-checked (confidence 4).
- No Ubuntu Touch port (the existing one targets the Nothing Phone 1).

## 7. Brands (models sold in France)

- **Pixel**: the easiest to unlock. Pixel 1 to 3a (Snapdragon): decent ports, 3a the best maintained. Pixel 6 and later (Tensor): weak Linux support. Best for unlocking, not for support.
- **Samsung**: European models are unlockable. 2012-2016: the area richest in ports. 2017-2022: mostly experimental, LineageOS better served. Strength: the stock kernel has a charging switch.
- **Xiaomi**: official unlocking via Mi Unlock, with an imposed waiting period; tightened since HyperOS (2023-2024). Only Snapdragon models are worth it (Poco F1 the best, Redmi Note 4, Redmi 2, Mi A1/A2). Avoid MediaTek Redmis (confidence 6).
- **OnePlus 6/6T, Poco F1**: the mainline reference, and a mainline charging switch via `qcom_smbx` (confidence 6, to be tested).
- **Nothing**: bootloader officially unlockable, but CMF uses MediaTek. Nothing Phone (1) on Qualcomm, experimental port.

## Sources

- Device categories: https://docs.postmarketos.org/pmaports/main/packaging/device-categorization.html
- Hackaday, limiting the voltage: https://hackaday.com/2026/02/01/limiting-battery-risk-on-repurposed-smartphones-with-postmarketos/
- bryansplace procedure: https://github.com/bryansplace/PostmarketOS-limit-battery-voltage
- chargecap: https://github.com/fanzu8/chargecap
- HN thread on a home server: https://news.ycombinator.com/item?id=42340065
- Huawei stops the codes: https://www.gsmarena.com/huaweis_bootloader_unlock_service_is_being_shut_down-news-31268.php
- Nura blog: https://nura.eco/blog/2026/02/26/pmOS-update-2026-02/
- CMF Phone 1 pmOS port: https://github.com/xxxvik-xakerxxx/nothing-tetris-pmaports
- cmf-mainline: https://github.com/rajmahavir/cmf-mainline
- Kernel code: torvalds/linux `drivers/power/supply`; LineageOS `android_kernel_samsung_*` (sec_battery); LineageOS `android_device_samsung_a21s-common`
