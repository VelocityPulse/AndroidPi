//! Render every screen with made-up data, to check the layout on a PC:
//!
//!     cargo run --release --example preview -- <dejavu font dir> <output dir>
//!
//! It also times the animation frames; build it for the phone to time them there.

use std::error::Error;
use std::path::PathBuf;

use status_screen::canvas::{Canvas, Fonts, copy_rects};
use status_screen::config::Config;
use status_screen::data::*;
use status_screen::history::{self, History};
use status_screen::painter::{PROCESSES_PAGE, PULSE_PAGE, Painter, Part, STATUS_PAGE};
use status_screen::pulse::{CoreReading, Fast, Pulse, Slow};
use status_screen::pulse_page::PulseInfo;
use status_screen::text;

const WIDTH: u32 = 720;
const HEIGHT: u32 = 1560;

fn status() -> Status {
    const GB: u64 = 1 << 30;
    Status {
        time: "14:07".into(),
        date: "Saturday, December 12".into(),
        host: "androidPi1".into(),
        uptime: "1d 3h 05m".into(),
        battery: Battery {
            capacity: 52,
            state: ChargeState::Paused,
            voltage: 3.87,
            current: -112,
            temp: 27.4,
        },
        network: Network {
            ssid: "home-wifi".into(),
            ip: "192.168.1.50".into(),
            signal: 0.77,
        },
        system: System {
            cpus: 8,
            temps: vec![
                (text::BIG_CORES, Some(41.0)),
                (text::LITTLE_CORES, Some(40.0)),
                (text::GPU, Some(39.0)),
                (text::BATTERY, Some(27.0)),
            ],
            mem_used: GB * 9 / 10,
            mem_total: GB * 27 / 10,
            disks: vec![
                Disk {
                    mount: "/".into(),
                    used: GB * 2,
                    total: GB * 7 / 2,
                    free: GB * 13 / 10,
                },
                Disk {
                    mount: "/home".into(),
                    used: GB,
                    total: GB * 23,
                    free: GB * 21,
                },
            ],
        },
        services: vec![
            ("sshd".into(), true),
            ("networkmanager".into(), true),
            ("charge-limit".into(), false),
        ],
    }
}

fn processes() -> ProcessTable {
    let processes = (0..40)
        .map(|i| Process {
            pid: 100 + i,
            user: ["root", "caddy", "messagebus"][i as usize % 3].into(),
            cpu: (96.0 - 17.0 * f64::from(i)).max((8 - i.min(8)) as f64 * 0.4),
            rss: 1 << (26 - i % 8),
            command: match i % 3 {
                0 => "/usr/sbin/NetworkManager -n".into(),
                1 => "[kworker/u16:2]".into(),
                _ => "/usr/local/bin/a-service --with a very long command line that must be cut"
                    .into(),
            },
            kernel: i % 3 == 1,
        })
        .collect();
    ProcessTable {
        clock: "14:07:32".into(),
        mem_used: 900 << 20,
        mem_total: 2700 << 20,
        swap_used: 120 << 20,
        swap_total: 1350 << 20,
        processes,
        total: 183,
        running: 2,
    }
}

/// The live state after five minutes of made-up activity.
fn busy_pulse(status: &Status) -> Pulse {
    let mut pulse = Pulse::default();
    for i in 0..=300 {
        let t = f64::from(i);
        let wave = |k: f64| 0.5 + 0.5 * (t * k).sin();
        let burst = if (110..160).contains(&i) {
            2_400_000.0
        } else {
            9_000.0
        };
        pulse.record(
            t,
            0.08 + 0.6 * wave(0.05) * wave(0.19),
            burst * (0.4 + 0.6 * wave(0.21)),
            30_000.0 * wave(0.09) * wave(0.31),
        );
    }
    for i in 0..=20 {
        let cores = [0.72, 0.35, 0.18, 0.55, 0.09, 0.27, 0.93, 0.64]
            .into_iter()
            .enumerate()
            .map(|(number, usage)| CoreReading {
                number,
                usage,
                freq: if number < 6 { 1352 } else { 1976 },
                max_freq: if number < 6 { 1690 } else { 2184 },
            })
            .collect();
        let t = 298.0 + f64::from(i) * 0.1;
        pulse.push(Fast { cores, cpu: 0.46 });
        pulse.advance(t);
    }
    pulse.set_slow(
        300.0,
        Slow {
            clock: "14:07:32".into(),
            second: 32.0,
            uptime: status.uptime.clone(),
            battery: status.battery.clone(),
            temps: status.system.temps.clone(),
            interrupts: 1840.0,
            switches: 3260.0,
            read: 0.0,
            written: 41_000.0,
            running: 2,
            tasks: 183,
        },
    );
    pulse
}

/// The live state of the preview, with its process table.
fn with_table(status: &Status) -> Pulse {
    let mut pulse = busy_pulse(status);
    pulse.set_table(processes());
    pulse.fps = 29.0;
    pulse.advance(300.0);
    pulse
}

/// Frames must leave no trace, stay inside the boxes they report, and are timed.
fn check_frames(
    painter: &mut Painter,
    page: usize,
    full: &Canvas,
    status: &Status,
) -> Result<(), Box<dyn Error>> {
    let mut frame = full.clone();
    painter.frame(&mut frame, page, &with_table(status), Part::All);
    assert!(
        frame.pixels() == full.pixels(),
        "page {page}: a frame moved"
    );

    let mut idle = Pulse::default();
    idle.set_slow(0.0, busy_pulse(status).slow.ok_or("no readings")?);
    let drawn = painter.frame(&mut frame, page, &idle, Part::All);
    let mut expected = full.pixels().to_vec();
    copy_rects(&mut expected, &frame, &drawn);
    assert!(
        expected == frame.pixels(),
        "page {page}: drawn outside its boxes"
    );

    let mut moving = with_table(status);
    let mut screen = vec![0; frame.pixels().len()];
    let start = std::time::Instant::now();
    for i in 0..200 {
        // A new ranking every three seconds and fresh readings ten times a
        // second, as on the phone.
        if i % 3 == 0 {
            let pids = moving.row_pids();
            let readings: Vec<(u32, f64)> = pids
                .iter()
                .take(6)
                .map(|&pid| (pid, f64::from((pid + i) % 40)))
                .collect();
            moving.set_row_cpu(&readings);
        }
        if i % 90 == 0 {
            let mut next = processes();
            next.processes.rotate_left(i as usize / 90 % 3);
            moving.set_table(next);
        }
        moving.advance(300.0 + f64::from(i) / 30.0);
        let part = [Part::Graphs, Part::Liquid][i as usize % 2];
        let drawn = painter.frame(&mut frame, page, &moving, part);
        copy_rects(&mut screen, &frame, &drawn);
    }
    std::hint::black_box(&screen);
    println!("page {page}: {:?} per frame", start.elapsed() / 200);
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args_os().skip(1).map(PathBuf::from);
    let (Some(fonts), Some(out)) = (arguments.next(), arguments.next()) else {
        return Err("usage: preview <dejavu font dir> <output dir>".into());
    };
    std::fs::create_dir_all(&out)?;

    let mut history = History::default();
    for i in 0..300 {
        let t = f64::from(i);
        history::push(&mut history.battery, 50.0 + 5.0 * (t / 40.0).sin());
        history::push(&mut history.cpu, 12.0 + 30.0 * (t / 17.0).sin().powi(8));
        history::push(
            &mut history.cpu_temp,
            34.0 + 22.0 * (t / 55.0).sin().powi(2),
        );
    }

    let mut painter = Painter::new(Fonts::load(&fonts)?, Config::default());
    let canvas = || Canvas::new(WIDTH, HEIGHT).ok_or("bad size");
    let (mut main, mut second, mut live) = (canvas()?, canvas()?, canvas()?);
    let mut output = canvas()?;
    let (status, table) = (status(), processes());
    let pulse = busy_pulse(&status);
    let info = PulseInfo {
        history: &history,
        frame_cost: 0.0082,
        frames_per_second: 29.0,
    };

    painter.status(&mut main, &status, &history, &pulse);
    let mut pulse = pulse;
    pulse.set_table(table.clone());
    pulse.fps = 29.0;
    pulse.advance(300.0);
    painter.processes(&mut second, &pulse);
    painter.pulse(&mut live, &pulse, &info);
    std::fs::write(out.join("screenshot.png"), main.png()?)?;
    std::fs::write(out.join("screenshot-2.png"), second.png()?)?;
    std::fs::write(out.join("screenshot-3.png"), live.png()?)?;
    check_frames(&mut painter, STATUS_PAGE, &main, &status)?;
    check_frames(&mut painter, PROCESSES_PAGE, &second, &status)?;
    check_frames(&mut painter, PULSE_PAGE, &live, &status)?;

    painter.countdown(&mut output, &main, 7.0);
    std::fs::write(out.join("screenshot-dim.png"), output.png()?)?;
    painter.power_menu(&mut output, &main, 0);
    std::fs::write(out.join("screenshot-menu.png"), output.png()?)?;
    painter.message(&mut output, text::REBOOT_NOW, text::REBOOT_WAIT);
    std::fs::write(out.join("message.png"), output.png()?)?;
    Ok(())
}
