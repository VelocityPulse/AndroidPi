//! The daemon: event loop around the framebuffer, the input devices and sysfs.

mod input;
mod monitor;
mod processes;
mod screen;
mod sys;

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

use status_screen::canvas::{Canvas, Fonts};
use status_screen::config::Config;
use status_screen::painter::Painter;
use status_screen::text;
use status_screen::ui::{Action, Choice, Redraw, Ui};

use self::monitor::Monitor;
use self::processes::Processes;
use self::screen::Screen;

const PIDFILE: &str = "/run/status-screen.pid";
/// Page 1; the other captures are named after it.
const SCREENSHOT: &str = "/var/lib/status-screen/screenshot.png";
const FONT_DIR: &str = "/usr/share/fonts/dejavu";

static SCREENSHOT_REQUESTED: AtomicBool = AtomicBool::new(false);
static WAKE_WRITE: AtomicI32 = AtomicI32::new(-1);

extern "C" fn on_sigusr1(_: libc::c_int) {
    SCREENSHOT_REQUESTED.store(true, Ordering::SeqCst);
    // Makes poll() return at once. write() is async-signal-safe.
    let byte = 0u8;
    unsafe {
        libc::write(
            WAKE_WRITE.load(Ordering::SeqCst),
            (&raw const byte).cast(),
            1,
        )
    };
}

/// SIGUSR1 -> screenshot. Returns the read end of the wake-up pipe.
fn install_signal_handler() -> io::Result<libc::c_int> {
    let mut pipe = [0; 2];
    sys::check(unsafe { libc::pipe2(pipe.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) })?;
    WAKE_WRITE.store(pipe[1], Ordering::SeqCst);
    // SAFETY: an all-zero sigaction is valid: no flags and an empty mask.
    let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
    action.sa_sigaction = on_sigusr1 as extern "C" fn(libc::c_int) as usize;
    sys::check(unsafe { libc::sigaction(libc::SIGUSR1, &action, std::ptr::null_mut()) })?;
    Ok(pipe[0])
}

/// Canvases exist only while something is drawn, so an idle daemon stays small.
struct Buffers {
    /// Current page, without overlay.
    frame: Canvas,
    /// What goes to the screen.
    output: Canvas,
    /// Other page, during a slide.
    incoming: Canvas,
}

impl Buffers {
    fn new(width: u32, height: u32) -> io::Result<Self> {
        let canvas =
            || Canvas::new(width, height).ok_or_else(|| io::Error::other("bad screen size"));
        Ok(Self {
            frame: canvas()?,
            output: canvas()?,
            incoming: canvas()?,
        })
    }
}

/// Length of the slide over a whole screen, in seconds.
const SLIDE: f64 = 0.2;

struct Daemon {
    config: Config,
    screen: Screen,
    painter: Painter,
    monitor: Monitor,
    processes: Processes,
    buffers: Option<Buffers>,
    start: Instant,
}

impl Daemon {
    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    fn render(&mut self, page: usize, target: &mut Canvas) {
        let now = self.now();
        if page == 0 {
            let status = self.monitor.collect(now);
            self.painter.status(target, &status, &self.monitor.history);
        } else {
            let table = self.processes.collect(now);
            self.painter.processes(target, &table);
        }
    }

    fn render_gauges(&mut self, page: usize, target: &mut Canvas) {
        let now = self.now();
        if page == 0 {
            let cpu = self.monitor.cpu(now);
            self.painter.cpu(target, Monitor::cpus(), cpu);
        } else {
            let cores = self.processes.cores(now);
            self.painter.cores(target, &cores);
        }
    }

    /// Move the pages from `from` to `to` pixels away from their place, slowing
    /// down towards the end.
    fn animate(&mut self, b: &Buffers, from: f32, to: f32, direction: i8) {
        let width = self.screen.width() as f32;
        let duration = SLIDE * f64::from(((to - from).abs() / width).sqrt());
        let start = self.now();
        loop {
            let done = ((self.now() - start) / duration.max(1e-3)).min(1.0);
            let eased = 1.0 - (1.0 - done).powi(3);
            let offset = from + (to - from) * eased as f32;
            self.screen
                .slide(&b.frame, &b.incoming, offset.round() as u32, direction);
            if done >= 1.0 {
                break;
            }
        }
    }

    fn apply(&mut self, action: Action) -> io::Result<()> {
        if action == Action::Sleep {
            self.buffers = None;
        }
        if matches!(action, Action::Idle | Action::Sleep) {
            return Ok(());
        }
        let (width, height) = (self.screen.width(), self.screen.height());
        let mut b = match self.buffers.take() {
            Some(buffers) => buffers,
            None => Buffers::new(width, height)?,
        };
        match action {
            Action::Idle | Action::Sleep => {}
            Action::Shutdown(choice) => {
                let (command, title, subtitle) = if choice == Choice::Poweroff {
                    ("poweroff", text::POWEROFF_NOW, text::POWEROFF_WAIT)
                } else {
                    ("reboot", text::REBOOT_NOW, text::REBOOT_WAIT)
                };
                self.painter.message(&mut b.output, title, subtitle);
                self.screen.show(&b.output);
                // Hand over to OpenRC.
                if let Err(error) = Command::new(command).spawn() {
                    eprintln!("status-screen: {command}: {error}");
                }
            }
            Action::Menu { selected } => {
                self.painter.power_menu(&mut b.output, &b.frame, selected);
                self.screen.show(&b.output);
            }
            Action::Turn {
                page,
                direction,
                remaining,
            } => {
                self.render(page, &mut b.incoming);
                self.animate(&b, 0.0, width as f32, direction);
                std::mem::swap(&mut b.frame, &mut b.incoming);
                self.painter.countdown(&mut b.output, &b.frame, remaining);
                self.screen.show(&b.output);
            }
            Action::Drag { page, dx, prepare } => {
                if prepare {
                    self.render(page, &mut b.incoming);
                }
                let direction = if dx < 0.0 { -1 } else { 1 };
                let offset = dx.abs().round() as u32;
                self.screen.slide(&b.frame, &b.incoming, offset, direction);
            }
            Action::Settle {
                page,
                dx,
                commit,
                prepare,
                remaining,
            } => {
                if prepare {
                    self.render(page, &mut b.incoming);
                }
                let direction = if dx < 0.0 { -1 } else { 1 };
                let target = if commit { width as f32 } else { 0.0 };
                self.animate(&b, dx.abs().min(width as f32), target, direction);
                if commit {
                    std::mem::swap(&mut b.frame, &mut b.incoming);
                }
                self.painter.countdown(&mut b.output, &b.frame, remaining);
                self.screen.show(&b.output);
            }
            Action::Show {
                page,
                redraw,
                menu,
                remaining,
            } => {
                match redraw {
                    Redraw::Nothing => {}
                    Redraw::Gauges => self.render_gauges(page, &mut b.frame),
                    Redraw::Page => self.render(page, &mut b.frame),
                }
                match menu {
                    Some(selected) => self.painter.power_menu(&mut b.output, &b.frame, selected),
                    None => self.painter.countdown(&mut b.output, &b.frame, remaining),
                }
                self.screen.show(&b.output);
            }
        }
        self.buffers = Some(b);
        Ok(())
    }

    /// Save both pages, the dim phase and the power menu as PNG files, without
    /// lighting the panel.
    fn screenshot(&mut self) -> io::Result<()> {
        let path = Path::new(SCREENSHOT);
        if let Some(directory) = path.parent() {
            std::fs::create_dir_all(directory)?;
        }
        if self.processes.needs_warm_up(self.now()) {
            self.processes.collect(self.now()); // CPU figures need two samples
            std::thread::sleep(Duration::from_secs(1));
        }
        let Buffers {
            mut frame,
            mut output,
            mut incoming,
        } = Buffers::new(self.screen.width(), self.screen.height())?;
        self.render(0, &mut frame);
        self.render(1, &mut incoming);
        save(&frame, path.to_path_buf())?;
        save(&incoming, variant(path, "-2"))?;
        self.painter
            .countdown(&mut output, &frame, 7.0_f64.min(self.config.dim_before));
        save(&output, variant(path, "-dim"))?;
        self.painter.power_menu(&mut output, &frame, 0);
        save(&output, variant(path, "-menu"))
    }
}

fn variant(path: &Path, suffix: &str) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{stem}{suffix}.png"))
}

fn save(canvas: &Canvas, path: PathBuf) -> io::Result<()> {
    let temporary = path.with_extension("png.tmp");
    std::fs::write(&temporary, canvas.png()?)?;
    std::fs::rename(temporary, path)
}

pub fn run() -> io::Result<()> {
    std::fs::write(PIDFILE, std::process::id().to_string())?;
    let wake = install_signal_handler()?;
    let config = Config::from_env();
    let screen = Screen::open(&config)?;
    let fonts = Fonts::load(Path::new(FONT_DIR))?;
    let mut ui = Ui::new(
        screen.width(),
        screen.height(),
        config.screen_timeout,
        config.dim_before,
    );
    let mut inputs = input::open(screen.width(), screen.height())?;
    let mut daemon = Daemon {
        painter: Painter::new(fonts, config.clone()),
        monitor: Monitor::new(config.services.clone()),
        processes: Processes::new(),
        config,
        screen,
        buffers: None,
        start: Instant::now(),
    };
    daemon.screen.power(false);

    let mut polled: Vec<libc::pollfd> = inputs
        .iter()
        .map(|input| input.raw_fd())
        .chain([wake])
        .map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        })
        .collect();
    loop {
        let now = daemon.now();
        daemon.monitor.sample_history(now);
        let timeout = ui.timeout(now, daemon.monitor.until_next_sample(now));
        polled.iter_mut().for_each(|p| p.revents = 0);
        // An interrupted poll (signal) simply starts the next iteration early.
        unsafe {
            libc::poll(
                polled.as_mut_ptr(),
                polled.len() as libc::nfds_t,
                (timeout * 1000.0).ceil() as i32,
            )
        };
        let now = daemon.now();
        for (input, poll) in inputs.iter_mut().zip(&polled) {
            if poll.revents != 0 {
                input.read(|event| {
                    if let Some(gesture) = event.gesture {
                        ui.gesture(gesture);
                    }
                    ui.event(event.type_, event.code, event.value, now);
                });
            }
        }
        if polled.last().is_some_and(|p| p.revents != 0) {
            let mut drain = [0u8; 64];
            unsafe { libc::read(wake, drain.as_mut_ptr().cast(), drain.len()) };
        }

        if SCREENSHOT_REQUESTED.swap(false, Ordering::SeqCst)
            && let Err(error) = daemon.screenshot()
        {
            eprintln!("status-screen: screenshot: {error}");
        }

        let now = daemon.now();
        let action = ui.step(now);
        // Once shutting down every step is `Idle`: the farewell screen stays lit.
        if matches!(action, Action::Shutdown(_)) {
            daemon.screen.power(true);
            daemon.screen.dim(false);
        } else {
            daemon.screen.power(ui.screen_on());
            if ui.screen_on() {
                daemon.screen.dim(ui.dimmed(now));
            }
        }
        daemon.apply(action)?;
    }
}

/// Smoke tests of what does not need the phone: run them on any Linux.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_from_a_real_kernel() {
        let mut monitor = Monitor::new(vec!["no-such-service".into()]);
        monitor.collect(1.0);
        let status = monitor.collect(3.0);
        assert!(!status.host.is_empty());
        assert!(status.system.cpus > 0);
        assert!(status.system.mem_total > status.system.mem_used);
        assert_eq!(status.system.disks[0].mount, "/");
        assert_eq!(status.services, [("no-such-service".to_string(), false)]);

        let mut processes = Processes::new();
        processes.collect(1.0);
        let table = processes.collect(2.0);
        assert!(table.total >= table.processes.len());
        assert!(!table.cores.is_empty());
        assert!(
            table
                .processes
                .iter()
                .all(|p| !p.user.is_empty() && !p.command.is_empty())
        );
        assert!(table.processes.iter().any(|p| p.rss > 0));
    }

    #[test]
    fn reads_interfaces_and_users() {
        // Some systems (WSL) add a second address to the loopback interface.
        assert!(
            sys::ipv4_address("lo")
                .parse::<std::net::Ipv4Addr>()
                .is_ok()
        );
        assert_eq!(sys::ipv4_address("no-such-if"), "");
        assert_eq!(sys::user_name(0), "root");
    }

    #[test]
    fn sigusr1_wakes_the_poll() {
        let wake = install_signal_handler().unwrap();
        unsafe { libc::raise(libc::SIGUSR1) };
        let mut polled = libc::pollfd {
            fd: wake,
            events: libc::POLLIN,
            revents: 0,
        };
        assert_eq!(unsafe { libc::poll(&mut polled, 1, 1000) }, 1);
        assert!(SCREENSHOT_REQUESTED.swap(false, Ordering::SeqCst));
    }
}
