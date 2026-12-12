# status-screen

Touch status screen for a headless phone server: clock, battery, network,
system, services, and an htop-like process page. The panel stays off until a
button or a touch wakes it.

Two implementations for now:

- **Rust** (`src/`), installed on the A20e since 2026-12-12. Buttons and touch
  still have to be checked on the device with it.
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

- Pages are redrawn every second instead of every 2 s; the processor gauges
  move 10 times a second, each figure covering the last half second.
- A page follows the finger during a swipe, and goes back if released before a
  third of the screen without a flick.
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
| `src/painter.rs`, `src/canvas.rs` | Page layouts and drawing primitives |
| `src/parse.rs`, `src/cores.rs`, `src/history.rs`, `src/gesture.rs` | `/proc` parsers, gauge averaging, saved history, touch gestures |
| `src/linux/` | Framebuffer, input devices, sysfs, event loop |
