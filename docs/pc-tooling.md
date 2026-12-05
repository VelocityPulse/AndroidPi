# Tooling on the Windows PC (state as of 2026-12-02)

## Already present
- WSL2 with Ubuntu 24.04 (default distribution), git and Python 3.12 inside. `sudo` asks for the password there: `apt` commands must be run by Clément.
- Windows side: git, adb and fastboot (Android SDK, `%LOCALAPPDATA%\Android\Sdk\platform-tools`), scoop.

## To install
1. **usbipd-win** (Windows): passes a USB device from Windows to WSL. Missing from the scoop buckets (main, extras, nonportable), hence an exception to the scoop rule:
   ```powershell
   winget install --exact dorssel.usbipd-win
   ```
2. **pmbootstrap** (in Ubuntu WSL): Ubuntu's `apt` version is too old, and PyPI is abandoned (all versions removed). Install from the Nura forge with pipx. Installed on 2026-12-02, version 3.13.0.
   ```bash
   sudo apt update && sudo apt install -y pipx
   pipx install git+https://gitlab.nura.eco/nura/pmbootstrap.git
   ```
   Update: `pipx upgrade pmbootstrap`.
3. **Heimdall**: nothing to install separately. `pmbootstrap flasher` installs it in its own environment (confidence 8).

## Plugging the phone into WSL
In an administrator PowerShell, once per device:
```powershell
usbipd list
usbipd bind --busid <BUSID>
```
Then, at every session (normal PowerShell):
```powershell
usbipd attach --wsl --busid <BUSID> --auto-attach
```
`--auto-attach` matters: when switching to Download mode, the phone disconnects and reappears as a different USB device.

## Samsung Galaxy S20 FE
Two variants in France, two pages on the wiki (wiki.nura.eco):
- SM-G780F, Exynos 990 chip, codename `samsung-r8s`
- SM-G781B (5G), Snapdragon 865 chip, codename `samsung-r8q`

Both are listed as **"Not Packaged"**: no port in pmaports, so no ready-made install with `pmbootstrap init`. The port would have to be created from scratch.

## Samsung Galaxy A20e (checked on 2026-12-02)
- SM-A202F, Exynos 7884B, codename `samsung-a20e`. Wiki: wiki.nura.eco/wiki/Samsung_Galaxy_A20e_(samsung-a20e).
- Downstream category, **not packaged** (missing from pmaports), but **boots**: a contributor published an adapted 4.4 kernel (github.com/faveoled/android_kernel_exynos_7885, branch `a20e-pmos`, defconfig `a20e_pmos_defconfig`). A screenshot shows it running Sxmo.
- Status: USB networking Y, eMMC Y, touch Y, screen P, Wi-Fi P, `pmbootstrap flasher` N (manual flashing), encryption N, battery untested.
- Charging: this kernel's `drivers/battery_v2/sec_battery.c` driver exposes `batt_slate_mode` (and `store_mode`), not `batt_full_capacity`. So a 55/45% limit is doable with the loop service (code checked, real behavior untested: confidence 7).
- Remaining work: build the local port (next section), then flash by hand.

## Local A20e port (`devices/samsung-a20e/`)
Built from the archived `samsung-a20` port (same chip) in pmaports and faveoled's kernel (commit `b1ac988`, branch `a20e-pmos`). `devices/samsung-a20e/scripts/install-port.sh` copies both packages into pmbootstrap's pmaports and computes their checksums.

Order, in Ubuntu (WSL):
1. `pmbootstrap init`: all defaults, just to download pmaports.
2. `sh devices/samsung-a20e/scripts/install-port.sh`
3. `pmbootstrap init` again: vendor `samsung`, device `a20e`, interface `none`.
4. `pmbootstrap install`: builds the kernel and the image.

Not done yet: the firmware package (Wi-Fi, sound), and flashing (the wiki notes that `pmbootstrap flasher` does not work on this model).
