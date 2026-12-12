# Android Pi

Turn old Android phones, permanently plugged in, into small Linux machines: a server reachable over SSH, and optionally an information screen (system status, weather, photo album).

Principles:

- **Leave Android completely**: [postmarketOS](https://postmarketos.org) (renamed Nura in 2026), an Alpine-based Linux distribution, installed without a graphical interface.
- **Preserve the battery** of a phone that is always plugged in: charging is capped in software (cut off around 55%, resumed around 45%), without a smart plug.
- Everything is done legally, on hardware whose bootloader can be officially unlocked.

## Devices

| Device | Folder | State |
|---|---|---|
| Samsung Galaxy A20e (SM-A202F, Exynos 7884) | [`devices/samsung-a20e/`](devices/samsung-a20e/) | Running: postmarketOS with a kernel built from sources; Wi-Fi, SSH, charge limit and status screen work (see [state](devices/samsung-a20e/notes/state.md)). |
| Samsung Galaxy S20 FE | — | Not started yet. |

## Repository layout

```
docs/                       Cross-cutting knowledge, valid for all devices
  conclusions.md            Research summary: why postmarketOS, which phones, charging
  pc-tooling.md             PC-side tools (WSL, pmbootstrap, Heimdall, usbipd…)
  checking-charge-limit.md  How to check whether a model allows capping the charge
services/                   OpenRC services reusable from one device to another
  charge-limit/             Charge cap (batt_slate_mode of Samsung kernels)
  status-screen/            Touch status screen (battery, network, system, processes), Rust and Python
  fb-refresh/               Samsung framebuffer refresh (replaced by status-screen)
devices/<device>/           One folder per phone
  README.md                 Device index
  notes/                    Investigation notes (see below)
  pmaports/                 postmarketOS packages of the port (device-*, linux-*)
  scripts/                  Build, flash and debugging scripts
  logs/                     Logs retrieved from the phone (text; raw ones in logs/raw/)
  screenshots/              Screenshots of the phone's screen
  local/                    Firmware, images, binaries: never versioned (see .gitignore)
tools/                      Binary PC tools (Heimdall, Bifrost): never versioned
```

### Investigation notes

Each device has the same note structure, kept up to date at every session:

| File | Content |
|---|---|
| `state.md` | Where things stand: what works, what is left, next steps |
| `pitfalls.md` | Pitfalls encountered: symptom, cause, workaround |
| `methods.md` | Working and debugging techniques that have proven themselves |
| `journal.md` | Timeline of attempts and their results |
| `trends.md` | General lessons, valid beyond this device |

For a new device: copy this structure into `devices/<brand>-<model>/`.

## What is not in the repository

Samsung firmware, flashable images, TWRP and binary tools stay local (`devices/*/local/`, `tools/`): they are large, often under the manufacturer's license, and can be downloaded again (Bifrost for the firmware, twrp.me for TWRP, Heimdall from Henrik Grimler's repository). Personal data (password, Wi-Fi network, MAC addresses) is masked.
