//! Render every screen with made-up data, to check the layout on a PC:
//!
//!     cargo run --release --example preview -- <dejavu font dir> <output dir>

use std::error::Error;
use std::path::PathBuf;

use status_screen::canvas::{Canvas, Fonts};
use status_screen::config::Config;
use status_screen::data::*;
use status_screen::history::{self, History};
use status_screen::painter::Painter;
use status_screen::text;

const WIDTH: u32 = 720;
const HEIGHT: u32 = 1560;

fn status() -> Status {
    const GB: u64 = 1 << 30;
    Status {
        time: "14:07".into(),
        clock: "14:07:32".into(),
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
            rx: 12_400.0,
            tx: 2_100.0,
        },
        system: System {
            cpu: 14.0,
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
    let cores = (0..8)
        .map(|n| Core {
            number: n,
            usage: [3.0, 55.0, 90.0, 12.0][n % 4],
            freq: 1352,
        })
        .collect();
    let processes = (0..40)
        .map(|i| Process {
            pid: 100 + i,
            user: ["root", "caddy", "messagebus"][i as usize % 3].into(),
            cpu: (96.0 - 6.0 * f64::from(i)).max(0.0),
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
        cores,
        mem_used: 900 << 20,
        mem_total: 2700 << 20,
        swap_used: 120 << 20,
        swap_total: 1350 << 20,
        processes,
        total: 183,
        running: 2,
    }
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
        history::push(&mut history.cpu, 12.0 + 10.0 * (t / 7.0).sin().abs());
    }

    let mut painter = Painter::new(Fonts::load(&fonts)?, Config::default());
    let canvas = || Canvas::new(WIDTH, HEIGHT).ok_or("bad size");
    let (mut main, mut second, mut output) = (canvas()?, canvas()?, canvas()?);
    let (status, table) = (status(), processes());

    let start = std::time::Instant::now();
    painter.status(&mut main, &status, &history);
    let first = start.elapsed();
    painter.status(&mut main, &status, &history);
    let cached = start.elapsed() - first;
    painter.processes(&mut second, &table);
    println!("status page: {first:?} with a cold glyph cache, then {cached:?}");

    std::fs::write(out.join("screenshot.png"), main.png()?)?;
    std::fs::write(out.join("screenshot-2.png"), second.png()?)?;
    // Redrawing a gauge alone must give the same pixels as the whole page.
    let mut partial = main.clone();
    painter.cpu(&mut partial, status.system.cpus, status.system.cpu);
    assert!(partial.pixels() == main.pixels(), "processor gauge moved");
    let mut partial = second.clone();
    painter.cores(&mut partial, &table.cores);
    assert!(partial.pixels() == second.pixels(), "core gauges moved");

    painter.countdown(&mut output, &main, 7.0);
    std::fs::write(out.join("screenshot-dim.png"), output.png()?)?;
    painter.power_menu(&mut output, &main, 0);
    std::fs::write(out.join("screenshot-menu.png"), output.png()?)?;
    painter.message(&mut output, text::REBOOT_NOW, text::REBOOT_WAIT);
    std::fs::write(out.join("message.png"), output.png()?)?;
    Ok(())
}
