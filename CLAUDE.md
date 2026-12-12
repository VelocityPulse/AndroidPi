# Android Pi

Turn old phones, plugged in permanently, into Linux machines: a CLI server reachable over SSH, and a home-automation screen (weather, photo album). The screen is optional.

Clément writes in French and lives in France. Reply in French. Everything else in this project is in English: code, comments, docs, notes, commit messages and the text shown on the devices' screens. The only French is the conversation with Clément.

## How to answer Clément

Two error patterns already made, not to repeat:

1. **Answering the general case instead of his case.** A generic answer, valid for anyone, instead of one filtered through his situation: in France, his phones, his constraints, his level. This has led in the past to US context, unexplained jargon and brands only skimmed. Before sending, ask what in the answer does not concern him, and remove it.
2. **Going beyond the question.** Adding unrequested advice, steps or remarks: what to ask his relatives, the time of day, leads he has ruled out. Answer the question asked, and nothing else.

Other rules:
- Give a confidence score (1 to 10) on any uncertain information, and say how to check it.
- Explain jargon on first use (port, mainline, downstream, sysfs…). His level: has often unlocked Android phones (boot menus, recovery), is discovering embedded Linux.
- When he rephrases what was said, quote the exact passage before confirming or correcting.
- Never produce a .docx.

## Hardware

| Device | Status | Notes |
|---|---|---|
| Huawei (pre-2023) | In the drawer, model unknown | No unlock code. Probably locked. |
| Samsung Galaxy S20 FE | In the drawer, exact variant (SM-G780F or SM-G781B) to confirm | Main candidate. No packaged postmarketOS port ("Not Packaged", 2026-12-02). PC tooling: `docs/pc-tooling.md`. |
| Samsung Galaxy A20e (SM-A202F) | **Running** (2026-12-12) | postmarketOS server `androidPi1`, charge limit and status screen. Details in `devices/samsung-a20e/`. |
| CMF Phone 1 (Nothing, MediaTek Dimensity 7300, codename `tetris`) | In reserve | postmarketOS port not mature (see docs/conclusions.md). |

Getting another phone from his relatives would be luck, not a plan. Do not suggest what to ask them.

## Decisions

- 2026-12-01: postmarketOS wherever possible, installed without a UI (`none` in `pmbootstrap init`). The graphical interface is added after installation with `apk`, depending on the device's role. Sxmo is the lightweight option.
- Charge limit: a looping service (OpenRC) that stops charging around 55% and resumes around 45%.
- 2026-12-05: the whole project is in English, including the on-device screens. Only the conversation stays in French.

## Requirements (non-negotiable)

- Leave Android completely: a clean, light OS, no bloatware or telemetry. He does not want to hear about Android anymore.
- Battery: cap the charge, at 50% if necessary.
- **No smart plug**, firm refusal. The charge limit must be in software.
- He accepts postmarketOS support less mature than the community category, at least for the Samsung.
- Nothing illegal ("no cracking"): the AI is there to guide the tinkering.

## Exploitability grid, models sold in France (confidence 7)

- **Very exploitable**: old Snapdragon from OnePlus, Xiaomi, Pixel 1 to 3a or Fairphone, and Samsung from 2012 to 2016.
- **Moderately**: Samsung from 2017 to 2022 (better served by LineageOS), recent Snapdragon, Motorola, Sony, Pixel 6 and later (Tensor).
- **Barely exploitable**: MediaTek, Huawei and Honor.

Two criteria decide: does the bootloader unlock, and is the chip supported by Linux?

## Key technical knowledge

Details and sources in `docs/conclusions.md`. Method to check a model in `docs/checking-charge-limit.md`.

- postmarketOS: Alpine-based Linux distribution, renamed **Nura** in September 2026 (postmarketos.org redirects to nura.eco; confidence 7-8). Installed with `pmbootstrap` from a Linux PC, unlocked bootloader required.
- Samsung: no fastboot. Flash in Download mode with Heimdall (`pmbootstrap flasher`), or through TWRP and `adb sideload` depending on the model. First access: USB networking, `ssh user@172.16.42.1`, then Wi-Fi with `nmcli`.
- Charging, Samsung downstream kernel: `sec_battery` exposes `batt_slate_mode` (1 stops, 0 restores), from the S III to the S10 generation (confidence 8). Kernels from 2019 on: `batt_full_capacity`, a cap in %. Downside: no security fixes, Wi-Fi or screen sometimes poorly handled.
- Charging, mainline kernel on old Samsung: no setting in sysfs. Only lever: lower the end-of-charge voltage in the device tree (around 3.8 V, i.e. 40 to 50%), to rebuild on every kernel update.
- OnePlus 6/6T and Poco F1 (pmi8998 charger chip): the mainline `qcom_smbx` driver allows writing `status` to cut USB input (confidence 6, to test).
- LineageOS: built-in charge control on Samsung from 2019 to 2022 (A21s, A71, A52, S20…). Fallback only, since he wants to leave Android.
- Huawei: unlock codes stopped in July 2018. Legal leads depending on the chip: PotatoNV with a test point, phone opened (Kirin 620 to 960, confidence 7), or a paid USB service such as DC-Unlocker (some old Kirin, confidence 5). Nothing beyond the Kirin 970. postmarketOS ports for Huawei are rare.
- Removing the battery: not recommended (the bootloader often refuses to boot). An already swollen battery must not stay plugged in.

## Open questions

- Exact models of both phones, and the Huawei's Kirin chip.
- If the Huawei is locked, which comes first: the server or the screen?

## Repository (public: github.com/VelocityPulse/AndroidPi)

- Layout described in `README.md`: `docs/` (cross-device), `services/` (reusable OpenRC services), `devices/<brand>-<model>/` (notes, pmaports, scripts, logs, screenshots), `devices/*/local/` and `tools/` never tracked.
- New device: new folder `devices/<brand>-<model>/` with the same notes layout (`state`, `pitfalls`, `methods`, `journal`, `trends`).
- The repo is public: never a password, SSID, MAC address, IMEI, serial number or key in a tracked file or a screenshot. Mask before committing.
- Scripts: paths relative to their own location, never a machine-specific absolute path.
- Commits: no Claude co-author mention.

## Next step

A20e: full knowledge base in `devices/samsung-a20e/` (state, pitfalls, methods, journal, lessons). Read it before resuming, and keep it up to date.

State as of 2026-12-12: the A20e port is finished and in use. It runs postmarketOS with a **kernel built from sources** (physwizz tree), reachable over Wi-Fi (`ssh androidPi1`), with the charge limit (55/45%), the status screen and a mail hub installed by another project (do not break it). The BOOT image is built by `devices/samsung-a20e/scripts/build-boot.sh` and can be flashed from the running phone. TWRP is in RECOVERY as a fallback. Nothing is planned on it; minor open points are in `notes/state.md`.

The phone user's password was chosen by Clément: Claude must not choose it. Root commands need it (only `doas reboot` does not): open a terminal window for him to type it.
