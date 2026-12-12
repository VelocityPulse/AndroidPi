# Galaxy A20e (SM-A202F) running postmarketOS

Everything we learn while porting postmarketOS (Nura) to the A20e. Keep it up to date at every session.

![Status screen](screenshots/status-screen-main.png)

## Investigation notes

| File | Content |
|---|---|
| [notes/state.md](notes/state.md) | Where things stand, what works, what is left |
| [notes/pitfalls.md](notes/pitfalls.md) | Pitfalls encountered, their symptom, their cause, the workaround |
| [notes/methods.md](notes/methods.md) | Working and debugging techniques that have proven themselves |
| [notes/journal.md](notes/journal.md) | Timeline of attempts and their results |
| [notes/trends.md](notes/trends.md) | General lessons, valid for other Samsung phones and other phones |

## Folder content

| Folder | Content |
|---|---|
| [pmaports/](pmaports/) | Port packages: `device-samsung-a20e` (deviceinfo, initramfs USB hook) and `linux-samsung-a20e` (kernel built from the physwizz tree, with its config) |
| [scripts/](scripts/) | Build (`install-port.sh`, `configure.sh`, `build-boot.sh`), boot images (`make-bootimg.py`, `make-vbmeta-disabled.py`, `make-recovery-img.py`), flashing (`flash-boot-on-phone.sh`, `flash-boot-and-watch.ps1`, `print-pit.sh`), debugging probes (`apply-markers.*`, `probe.snippet`, `*-test.sh`) |
| [logs/](logs/) | Phone logs: `sec_log*.txt` (Samsung kernel log), `dbg*.txt` (boot probe markers), `pit.txt` (partition table), `raw/` (raw dumps) |
| [screenshots/](screenshots/) | Status screen captures (the Wi-Fi network name is masked) |
| `local/` | Not versioned: stock firmware, TWRP, flashed test images |

Services used on this phone, shared by all devices: [`services/charge-limit`](../../services/charge-limit/), [`services/status-screen`](../../services/status-screen/). PC tooling: [`docs/pc-tooling.md`](../../docs/pc-tooling.md).
