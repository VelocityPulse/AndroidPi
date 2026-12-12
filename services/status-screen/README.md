# status-screen

Touch status screen for a headless phone server: clock, battery, network,
system, services, an htop-like process page and a "Pulse" page. The panel stays off until a
button or a touch wakes it.

Two implementations for now:

- **Rust** (`src/`), installed on the A20e since 2026-12-12. Touch works; the
  physical buttons still have to be checked with it.
- **Python** (`status-screen.py`), the previous one. Delete it once the Rust
  binary is validated.

The binary is a drop-in replacement: same path, same OpenRC script, environment
variables, history file, PID file and SIGUSR1 screenshots (`status-screenshot`).
It needs no runtime besides the DejaVu fonts (`font-dejavu`).

## Build and test (on the PC)

Run these from this directory, so that `.cargo/config.toml` is picked up.

```sh
rustup target add aarch64-unknown-linux-musl   # once
cargo test                                     # logic, drawing, parsers
cargo build --release --target aarch64-unknown-linux-musl
cargo run --release --example preview -- <dejavu font dir> <output dir>
```

The result is a static binary,
`target/aarch64-unknown-linux-musl/release/status-screen`. No C toolchain is
needed. The Linux side has a few extra smoke tests; build them for any Linux with
`cargo test --no-run --target <linux target>` and run the binary there.

## Install on the phone

```sh
scp target/aarch64-unknown-linux-musl/release/status-screen androidPi1:/tmp/
ssh -t androidPi1
```

Then on the phone:

```sh
doas cp /usr/local/bin/status-screen /usr/local/bin/status-screen.py   # backup
grep VmRSS /proc/$(cat /run/status-screen.pid)/status                   # memory before
doas rc-service status-screen stop
doas install -m 755 /tmp/status-screen /usr/local/bin/status-screen
doas rc-service status-screen start
doas status-screenshot                                                  # check the pages
grep VmRSS /proc/$(cat /run/status-screen.pid)/status                   # memory after
```

To check by hand: wake by each button and by touch, swipe, volume buttons,
dimming, sleep, long press, the power icon, "Reboot".

To go back: stop the service, copy `status-screen.py` over `status-screen`,
start the service.

`fb-refresh` has its own Rust version in [`../fb-refresh/`](../fb-refresh/),
built the same way.

## Differences from the Python version

- One visual style on three pages. Figures are redrawn every second (every 2 s
  before); gauges, graphs and liquids move at 30 frames a second.
- While a finger holds a page half way, both visible pages stay alive.
- The process page shows its frame rate in large figures. It ranks processes
  every 3 s, rows sliding to their new place, while each bar and percentage
  follows its process ten times a second.
- A page follows the finger during a swipe, and goes back if released before a
  third of the screen without a flick.
- A third page, "Pulse": one ring sector per core, processor and network curves,
  battery, temperatures and the 6 h of processor heat that were recorded but
  never shown.
- The 5 minute curves are recorded once a second even with the panel off, so
  the daemon is no longer completely idle then.
- The panel sleeps after 60 s instead of 30 s (`SCREEN_TIMEOUT`).
- A strip is left empty at the top, hidden by the corners and notch of the panel.
- `nmcli` runs in the background, so it freezes neither gauges nor slides.
- Text and shapes are anti-aliased; long commands are cut to the exact width.
- `nmcli` is called at most every 10 s (at once when the address changes)
  instead of every 2 s, and the IP address is read without running `ip`.
- Owner and command line are read only for the processes that are displayed.
- Canvases are freed while the panel is off.
- Control characters in a command line become spaces. The Python version raises
  an exception on a newline and restarts.

## Layout of the code

| File | Content |
|---|---|
| `src/ui.rs` | Wake, sleep, pages, power menu (no I/O) |
| `src/painter.rs`, `src/canvas.rs` | What the pages share, and drawing primitives |
| `src/status_page.rs`, `src/processes_page.rs`, `src/pulse_page.rs` | Page layouts |
| `src/pulse.rs`, `src/raster.rs` | Animation state and pixel loops |
| `src/parse.rs`, `src/cores.rs`, `src/history.rs`, `src/gesture.rs` | `/proc` parsers, gauge averaging, saved history, touch gestures |
| `src/linux/` | Framebuffer, input devices, sysfs, event loop |

## Cost of the animation

A frame of the Pulse page first took 21 ms on a Cortex-A53 core of the A20e with
straightforward per-pixel loops, then 9 ms. What made the difference: the ring is mapped to runs
and colour tables once, pictures are walked row by row, and only the moving boxes
are copied to the framebuffer. To time the frames on the device, build the preview for
it (`cargo build --release --target aarch64-unknown-linux-musl --example
preview`) and run it there with the DejaVu directory and an output directory.
