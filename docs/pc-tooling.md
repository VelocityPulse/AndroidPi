# Tooling on the Windows PC (state as of 2026-12-12)

## Already present
- WSL2 with Ubuntu 24.04 (default distribution), git and Python 3.12 inside. `sudo` asks for the password there: `apt` commands must be run by Clément.
- Windows side: git, adb and fastboot (Android SDK, `%LOCALAPPDATA%\Android\Sdk\platform-tools`), scoop.

## Installed for this project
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
3. **Heimdall**: the Windows build (`tools/heimdall.exe`, not versioned), with a WinUSB driver set by Zadig on the phone in Download mode. Heimdall inside WSL times out over usbipd (see the A20e pitfalls).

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

## Samsung Galaxy A20e
Port finished and running (2026-12-12): see [`devices/samsung-a20e/`](../devices/samsung-a20e/). postmarketOS does not package this model; the port is local.

Rebuilding from scratch, in Ubuntu (WSL, as root):
1. `pmbootstrap init`: all defaults, just to download pmaports.
2. `sh devices/samsung-a20e/scripts/install-port.sh`, then `sh devices/samsung-a20e/scripts/configure.sh`.
3. `pmbootstrap install`: builds the packages and the root filesystem.
4. `sh devices/samsung-a20e/scripts/build-boot.sh`: builds the only BOOT image that works on this phone.

Flashing: the root filesystem is written to SYSTEM from TWRP (sparse flashing corrupted it), BOOT can then be updated from the running phone. See the [methods](../devices/samsung-a20e/notes/methods.md). A from-scratch reinstall has not been replayed since the build script was written.
