//! Readings of the live page: cheap ones ten times a second, the rest once.

use status_screen::cores::CoreWindow;
use status_screen::parse::{self, CpuTicks};
use status_screen::pulse::{CoreReading, FAST_STEP, Fast, Pulse, RECORD_STEP, Slow};

use super::monitor::{Monitor, WIFI};
use super::sys;

const SLOW_STEP: f64 = 1.0;
const FLASH: &str = "mmcblk0";

fn frequency(number: usize, file: &str) -> u64 {
    let path = format!("/sys/devices/system/cpu/cpu{number}/cpufreq/{file}");
    sys::read_int(&path).max(0) as u64 / 1000
}

fn net_bytes(direction: &str) -> i64 {
    sys::read_int(&format!(
        "/sys/class/net/{WIFI}/statistics/{direction}_bytes"
    ))
}

/// Interrupts, context switches, flash bytes read and written since boot.
fn counters(stat: &str) -> [u64; 4] {
    let diskstats = sys::read("/proc/diskstats");
    let (read, written) = parse::disk_bytes(&diskstats, FLASH).unwrap_or_default();
    [
        parse::stat_counter(stat, "intr").unwrap_or(0),
        parse::stat_counter(stat, "ctxt").unwrap_or(0),
        read,
        written,
    ]
}

#[derive(Default)]
pub struct Sampler {
    cores: CoreWindow,
    total: CoreWindow,
    last_fast: Option<f64>,
    /// Time and counters of the last slow reading.
    last_slow: Option<(f64, [u64; 4])>,
    /// Highest frequency of each core, it never changes.
    max_freq: Vec<(usize, u64)>,
    /// Time, processor ticks, bytes received and sent at the last point of the
    /// graphs.
    recorded: Option<(f64, CpuTicks, i64, i64)>,
}

impl Sampler {
    fn max_freq(&mut self, number: usize) -> u64 {
        if let Some(&(_, max)) = self.max_freq.iter().find(|(n, _)| *n == number) {
            return max;
        }
        let max = frequency(number, "cpuinfo_max_freq");
        if max > 0 {
            self.max_freq.push((number, max));
        }
        max
    }

    fn fast(&mut self, now: f64) -> Fast {
        let stat = sys::read("/proc/stat");
        let total = parse::total_cpu(&stat).unwrap_or_default();
        let cpu = self.total.push(now, vec![(0, total)])[0].1 / 100.0;
        let cores = self
            .cores
            .push(now, parse::core_cpus(&stat))
            .into_iter()
            .map(|(number, usage)| CoreReading {
                number,
                usage: usage / 100.0,
                freq: frequency(number, "scaling_cur_freq"),
                max_freq: self.max_freq(number),
            })
            .collect();
        Fast { cores, cpu }
    }

    fn slow(&mut self, now: f64, monitor: &Monitor) -> Slow {
        let stat = sys::read("/proc/stat");
        let current = counters(&stat);
        let rates = self.last_slow.map_or([0.0; 4], |(then, previous)| {
            let elapsed = (now - then).max(0.1);
            std::array::from_fn(|i| current[i].saturating_sub(previous[i]) as f64 / elapsed)
        });
        self.last_slow = Some((now, current));
        let tasks = std::fs::read_dir("/proc")
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().as_encoded_bytes()[0].is_ascii_digit())
            .count();
        let local = sys::local_time();
        let uptime: f64 = sys::read("/proc/uptime")
            .split_whitespace()
            .next()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0);
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        Slow {
            clock: format!(
                "{:02}:{:02}:{:02}",
                local.tm_hour, local.tm_min, local.tm_sec
            ),
            second: f64::from(local.tm_sec) + f64::from(time.subsec_millis()) / 1000.0,
            uptime: status_screen::format::uptime(uptime as u64),
            battery: monitor.battery(),
            temps: monitor.temperatures(),
            interrupts: rates[0],
            switches: rates[1],
            read: rates[2],
            written: rates[3],
            running: parse::stat_counter(&stat, "procs_running").unwrap_or(0) as usize,
            tasks,
        }
    }

    pub fn until_next_record(&self, now: f64) -> f64 {
        self.recorded
            .map_or(0.0, |(then, ..)| RECORD_STEP - (now - then))
    }

    /// Add a point to the graphs if one is due. This goes on while the panel is
    /// off; it costs three small reads a second.
    pub fn record(&mut self, now: f64, pulse: &mut Pulse) {
        if self.until_next_record(now) > 0.02 {
            return;
        }
        let total = parse::total_cpu(&sys::read("/proc/stat")).unwrap_or_default();
        let (received, sent) = (net_bytes("rx"), net_bytes("tx"));
        if let Some((then, previous, rx, tx)) = self.recorded.replace((now, total, received, sent))
        {
            let elapsed = (now - then).max(0.1);
            let rate = |bytes: i64| bytes.max(0) as f64 / elapsed;
            let busy = total.busy_since(previous).unwrap_or(0.0) / 100.0;
            pulse.record(now, busy, rate(received - rx), rate(sent - tx));
        }
    }

    /// The panel goes off: forget all but what the graphs need.
    pub fn sleep(&mut self) {
        *self = Self {
            recorded: self.recorded,
            max_freq: std::mem::take(&mut self.max_freq),
            ..Self::default()
        };
    }

    /// Feed `pulse` with whatever is due.
    pub fn sample(&mut self, now: f64, pulse: &mut Pulse, monitor: &Monitor) {
        if self
            .last_fast
            .is_none_or(|then| now - then >= FAST_STEP - 0.01)
        {
            self.last_fast = Some(now);
            pulse.push(self.fast(now));
        }
        let due = self
            .last_slow
            .is_none_or(|(then, _)| now - then >= SLOW_STEP - 0.05);
        if due || pulse.slow.is_none() {
            pulse.set_slow(now, self.slow(now, monitor));
        }
    }
}
