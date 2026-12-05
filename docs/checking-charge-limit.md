# Checking a model's software charge limit (research of 2026-12-01)

## What exists
- **Mainline kernel** (under Nura/postmarketOS): on old Samsung phones (rt5033, max77693, max14577, max8997…), no switch or % threshold. There is only one lever: lowering the end-of-charge voltage in the device tree (for example 3.8 V, which gives about 40 to 50%).
  - The .dtb has to be recompiled.
  - A kernel update wipes the change.
  - The charger gets stuck if the battery is already above the new voltage.
- **Samsung downstream kernel** (sec_battery):
  - `batt_slate_mode` (1 cuts off, 0 restores) is writable by root on almost every generation. It is the switch LineageOS itself uses.
  - `batt_full_capacity` gives a cap in %, but only on kernels from about 2019 onward.
  - `store_mode` caps charging around 60 to 70%, but can only be disabled by rebooting.
- **LineageOS "Charging control"** on Samsung: a21s, a71, gta4l, gts4lv, sm7125, sm7325, sm6150, universal9830… (models from 2019 to 2022).
- **Stock One UI**: "Protect battery" (85%) from about One UI 4, with Adaptive and Maximum at 80% since One UI 6.1.

## Method, once the model number is known
1. Find the codename on the wiki (wiki.postmarketos.org/wiki/Devices), then note the category and the status of the Battery/Charging line.
2. Look at the port's kernel in pmaports (`device/*/linux-*`): mainline or downstream?
3. Mainline: find the charger in the model's .dts, then check `property_is_writeable` in `drivers/power/supply/<driver>.c`.
4. On the device: run `ls -l /sys/class/power_supply/*/`. The `-rw-` files are the candidates: `status`, `input_current_limit`, `charge_control_*`, `batt_slate_mode`, `batt_full_capacity`.
5. Write a value as root. Watch `status` and `current_now` for 5 minutes, then check that charging resumes.
6. If nothing is writable: lower the end-of-charge voltage in the device tree.
7. LineageOS side: look for `charging_control` in `android_device_samsung_<platform>`.

## Service
An OpenRC service running in a loop, reading `capacity` and flipping the switch with hysteresis (for example cut off at 55%, resume at 45%). A loop rather than a one-time write, because the setting is lost on reboot and can be reset when the charger is replugged.

Main sources: torvalds/linux drivers/power/supply; github.com/bryansplace/PostmarketOS-limit-battery-voltage; github.com/fanzu8/chargecap; LineageOS android_kernel_samsung_* (sec_battery); LineageOS android_device_samsung_a21s-common.
