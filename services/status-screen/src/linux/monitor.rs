//! Collects the data of the status page and keeps the history.

use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use status_screen::cores::CoreWindow;
use status_screen::data::{Battery, ChargeState, Disk, Network, Status, System};
use status_screen::history::{self, History};
use status_screen::parse::{self, CpuTicks};
use status_screen::{format, text};

use super::sys;

const BATTERY: &str = "/sys/class/power_supply/battery";
pub const WIFI: &str = "wlan0";
const HISTORY_FILE: &str = "/var/lib/status-screen/history.json";
/// Seconds between two calls to nmcli, the only external command: it costs far
/// more than all the file reads together.
const SSID_LIFETIME: f64 = 10.0;
const TIMEOUT: Duration = Duration::from_secs(3);

/// (label, thermal zone type).
const SENSORS: [(&str, &str); 4] = [
    (text::BIG_CORES, "BIG"),
    (text::LITTLE_CORES, "LITTLE"),
    (text::GPU, "G3D"),
    (text::BATTERY, "battery"),
];

fn unix_time() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

fn cpu_ticks() -> Option<CpuTicks> {
    parse::total_cpu(&sys::read("/proc/stat"))
}

/// Temperature file of each thermal zone, by zone type.
fn thermal_zones() -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir("/sys/class/thermal") else {
        return Vec::new();
    };
    let mut zones: Vec<(String, String)> = entries
        .filter_map(|entry| {
            let path = entry.ok()?.path().display().to_string();
            Some((sys::read(&format!("{path}/type")), format!("{path}/temp")))
        })
        .collect();
    zones.sort_by(|a, b| a.1.cmp(&b.1));
    zones
}

/// What a finished command printed.
fn output_of(mut child: Child) -> String {
    let mut output = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_string(&mut output);
    }
    output.trim().to_string()
}

/// Kill a command that takes too long.
fn stop(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

pub struct Monitor {
    pub history: History,
    services: Vec<String>,
    zones: Vec<(String, String)>,
    last_sample: Option<f64>,
    /// (time, received, sent).
    last_net: Option<(f64, i64, i64)>,
    /// (time, address, connection name).
    ssid: Option<(f64, String, String)>,
    /// nmcli run in progress: (start, address, process).
    query: Option<(Instant, String, Child)>,
    gauge: CoreWindow,
    /// Ticks at the previous history sample.
    cpu_window: Option<CpuTicks>,
}

impl Monitor {
    pub fn new(services: Vec<String>) -> Self {
        let saved = std::fs::read_to_string(HISTORY_FILE).unwrap_or_default();
        Self {
            history: History::from_json(&saved, unix_time()),
            services,
            zones: thermal_zones(),
            last_sample: None,
            last_net: None,
            ssid: None,
            query: None,
            gauge: CoreWindow::default(),
            cpu_window: None,
        }
    }

    pub fn until_next_sample(&self, now: f64) -> f64 {
        self.last_sample
            .map_or(0.0, |last| history::STEP - (now - last))
    }

    pub fn sample_history(&mut self, now: f64) {
        if self.until_next_sample(now) > 0.0 {
            return;
        }
        self.last_sample = Some(now);
        history::push(
            &mut self.history.battery,
            sys::read_int(&format!("{BATTERY}/capacity")) as f64,
        );
        // Average CPU use over the whole minute, not the last refresh.
        if let Some(ticks) = cpu_ticks() {
            if let Some(busy) = self
                .cpu_window
                .and_then(|previous| ticks.busy_since(previous))
            {
                history::push(&mut self.history.cpu, busy);
            }
            self.cpu_window = Some(ticks);
        }
        let temperature = self.thermal("BIG").unwrap_or(0.0);
        history::push(&mut self.history.cpu_temp, temperature);
        if let Err(error) = self.save_history() {
            eprintln!("status-screen: {HISTORY_FILE}: {error}");
        }
    }

    fn save_history(&self) -> std::io::Result<()> {
        if let Some(directory) = Path::new(HISTORY_FILE).parent() {
            std::fs::create_dir_all(directory)?;
        }
        let temporary = format!("{HISTORY_FILE}.tmp");
        std::fs::write(&temporary, self.history.to_json(unix_time()))?;
        std::fs::rename(temporary, HISTORY_FILE)
    }

    fn thermal(&self, zone: &str) -> Option<f64> {
        let (_, path) = self.zones.iter().find(|(kind, _)| kind == zone)?;
        Some(sys::read_int(path) as f64 / 1000.0)
    }

    pub fn temperatures(&self) -> Vec<(&'static str, Option<f64>)> {
        SENSORS
            .iter()
            .map(|&(label, zone)| (label, self.thermal(zone)))
            .collect()
    }

    /// CPU busy percentage over the last half second (load average is useless
    /// on this kernel: idle kernel threads in D state push it above 20).
    pub fn cpu(&mut self, now: f64) -> f64 {
        let Some(ticks) = cpu_ticks() else {
            return 0.0;
        };
        // The total counts as a single core.
        self.gauge.push(now, vec![(0, ticks)])[0].1
    }

    pub fn cpus() -> usize {
        sys::sysconf(libc::_SC_NPROCESSORS_ONLN) as usize
    }

    /// nmcli takes long enough to freeze the gauges and the sliding pages, so
    /// only the very first answer is waited for.
    fn connection_name(&mut self, now: f64, ip: &str) -> String {
        if let Some((started, address, mut child)) = self.query.take() {
            if let Ok(Some(_)) = child.try_wait() {
                self.ssid = Some((now, address, output_of(child)));
            } else if started.elapsed() > TIMEOUT {
                stop(child);
            } else {
                self.query = Some((started, address, child));
            }
        }
        // Asked again as soon as the address changes.
        let fresh = self
            .ssid
            .as_ref()
            .is_some_and(|(at, address, _)| now - at < SSID_LIFETIME && address == ip);
        if !fresh && self.query.is_none() {
            let child = Command::new("nmcli")
                .args(["-t", "-g", "GENERAL.CONNECTION", "dev", "show", WIFI])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn();
            if let Ok(mut child) = child {
                let started = Instant::now();
                if self.ssid.is_some() {
                    self.query = Some((started, ip.to_string(), child));
                } else {
                    while matches!(child.try_wait(), Ok(None)) && started.elapsed() < TIMEOUT {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    if let Ok(Some(_)) = child.try_wait() {
                        self.ssid = Some((now, ip.to_string(), output_of(child)));
                    } else {
                        stop(child);
                    }
                }
            }
        }
        self.ssid
            .as_ref()
            .map(|(_, _, name)| name.clone())
            .unwrap_or_default()
    }

    fn network(&mut self, now: f64) -> Network {
        let ip = sys::ipv4_address(WIFI);
        let ssid = self.connection_name(now, &ip);
        let quality =
            parse::wireless_quality(&sys::read("/proc/net/wireless"), WIFI).unwrap_or(0.0);
        let received = sys::read_int(&format!("/sys/class/net/{WIFI}/statistics/rx_bytes"));
        let sent = sys::read_int(&format!("/sys/class/net/{WIFI}/statistics/tx_bytes"));
        let (rx, tx) = self.last_net.map_or((0.0, 0.0), |(then, rx0, tx0)| {
            let elapsed = (now - then).max(0.1);
            (
                (received - rx0) as f64 / elapsed,
                (sent - tx0) as f64 / elapsed,
            )
        });
        self.last_net = Some((now, received, sent));
        Network {
            ssid,
            ip,
            signal: (quality / 70.0).min(1.0),
            rx,
            tx,
        }
    }

    pub fn battery(&self) -> Battery {
        let attribute = |name: &str| format!("{BATTERY}/{name}");
        let state = if sys::read(&attribute("batt_slate_mode")) == "1" {
            ChargeState::Paused
        } else {
            match sys::read(&attribute("status")).as_str() {
                "Charging" => ChargeState::Charging,
                "Full" => ChargeState::Full,
                _ => ChargeState::Discharging,
            }
        };
        Battery {
            capacity: sys::read_int(&attribute("capacity")),
            state,
            voltage: sys::read_int(&attribute("voltage_now")) as f64 / 1e6,
            current: sys::read_int(&attribute("current_now")),
            temp: sys::read_int(&attribute("temp")) as f64 / 10.0,
        }
    }

    fn disks(&self) -> Vec<Disk> {
        let device = |path: &str| std::fs::metadata(path).ok().map(|m| m.dev());
        let mut disks = Vec::new();
        let mut seen = Vec::new();
        for (mount, parent) in [("/", None), ("/home", Some("/"))] {
            let Some(id) = device(mount) else { continue };
            // A directory on the same device as its parent is not a mount point.
            if parent.is_some_and(|p| device(p) == Some(id)) || seen.contains(&id) {
                continue;
            }
            seen.push(id);
            if let Some((used, total, free)) = sys::disk_usage(mount) {
                disks.push(Disk {
                    mount: mount.to_string(),
                    used,
                    total,
                    free,
                });
            }
        }
        disks
    }

    fn system(&mut self, now: f64) -> System {
        let meminfo = sys::read("/proc/meminfo");
        let memory = parse::meminfo(&meminfo);
        let total = memory.get("MemTotal").copied().unwrap_or(0);
        let available = memory.get("MemAvailable").copied().unwrap_or(0);
        System {
            cpu: self.cpu(now),
            cpus: Self::cpus(),
            temps: self.temperatures(),
            mem_used: total.saturating_sub(available),
            mem_total: total,
            disks: self.disks(),
        }
    }

    pub fn collect(&mut self, now: f64) -> Status {
        let uptime: f64 = sys::read("/proc/uptime")
            .split_whitespace()
            .next()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0);
        let local = sys::local_time();
        let time = format!("{:02}:{:02}", local.tm_hour, local.tm_min);
        // tm_wday starts on Sunday, the names on Monday.
        let weekday = text::WEEKDAYS[(local.tm_wday as usize + 6) % 7];
        let month = text::MONTHS[local.tm_mon as usize % 12];
        Status {
            clock: format!("{time}:{:02}", local.tm_sec),
            time,
            date: format!("{weekday}, {month} {}", local.tm_mday),
            host: sys::hostname(),
            uptime: format::uptime(uptime as u64),
            battery: self.battery(),
            network: self.network(now),
            system: self.system(now),
            services: self
                .services
                .iter()
                .map(|name| {
                    (
                        name.clone(),
                        Path::new("/run/openrc/started").join(name).exists(),
                    )
                })
                .collect(),
        }
    }
}
