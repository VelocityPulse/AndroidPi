//! htop-like data: per-core usage, memory and swap, top processes.

use std::collections::{HashMap, VecDeque};

use status_screen::data::{Process, ProcessTable};
use status_screen::parse;

use super::sys;

/// More rows than any phone screen can show.
const ROWS: usize = 64;
/// Seconds between two readings of the rows shown, and seconds behind each.
const LIVE_STEP: f64 = 0.1;
const LIVE_WINDOW: f64 = 0.8;

struct Sample {
    pid: u32,
    cpu: f64,
    rss: u64,
    comm: String,
}

#[derive(Default)]
pub struct Processes {
    last_ticks: HashMap<u32, u64>,
    last_time: Option<f64>,
    users: HashMap<u32, String>,
    /// (time, ticks) of the rows shown, and the time of their last reading.
    live: HashMap<u32, VecDeque<(f64, u64)>>,
    last_live: f64,
}

impl Processes {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the last sample is too old to compute CPU figures from.
    pub fn needs_warm_up(&self, now: f64) -> bool {
        self.last_time.is_none_or(|then| now - then > 10.0)
    }

    fn samples(&mut self, now: f64) -> (Vec<Sample>, usize) {
        let elapsed = self
            .last_time
            .replace(now)
            .map(|then| now - then)
            .filter(|&d| d > 0.0);
        let page = sys::sysconf(libc::_SC_PAGESIZE);
        let ticks_per_second = sys::sysconf(libc::_SC_CLK_TCK) as f64;
        let mut samples = Vec::new();
        let mut current = HashMap::new();
        let mut running = 0;
        let entries = std::fs::read_dir("/proc").into_iter().flatten().flatten();
        for entry in entries {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|n| n.parse::<u32>().ok())
            else {
                continue;
            };
            let stat = sys::read(&format!("/proc/{pid}/stat"));
            let Some(stat) = parse::pid_stat(&stat) else {
                continue;
            };
            current.insert(pid, stat.ticks);
            running += usize::from(stat.state == 'R');
            let cpu = match (elapsed, self.last_ticks.get(&pid)) {
                (Some(elapsed), Some(&before)) => {
                    100.0 * stat.ticks.saturating_sub(before) as f64 / (elapsed * ticks_per_second)
                }
                _ => 0.0,
            };
            samples.push(Sample {
                pid,
                cpu,
                rss: stat.rss_pages * page,
                comm: stat.comm.to_string(),
            });
        }
        self.last_ticks = current;
        samples.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.rss.cmp(&a.rss)));
        (samples, running)
    }

    /// Owner and command line, read only for the rows that are displayed.
    fn describe(&mut self, sample: Sample) -> Process {
        let pid = sample.pid;
        let uid = parse::status_uid(&sys::read(&format!("/proc/{pid}/status"))).unwrap_or(0);
        let user = self
            .users
            .entry(uid)
            .or_insert_with(|| sys::user_name(uid))
            .clone();
        let command =
            parse::command_line(&std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default());
        // Kernel threads have no command line.
        let kernel = command.is_empty();
        let command = if kernel {
            format!("[{}]", sample.comm)
        } else {
            command
        };
        Process {
            pid,
            user,
            cpu: sample.cpu,
            rss: sample.rss,
            command,
            kernel,
        }
    }

    /// Current processor use of `pids`, percent of one core, over the last
    /// instants. Reads one small file per process, at most ten times a second.
    pub fn live_cpu(&mut self, now: f64, pids: &[u32]) -> Vec<(u32, f64)> {
        if now - self.last_live < LIVE_STEP - 0.01 {
            return Vec::new();
        }
        self.last_live = now;
        let ticks_per_second = sys::sysconf(libc::_SC_CLK_TCK) as f64;
        self.live.retain(|pid, _| pids.contains(pid));
        pids.iter()
            .filter_map(|&pid| {
                let stat = sys::read(&format!("/proc/{pid}/stat"));
                let ticks = parse::pid_stat(&stat)?.ticks;
                let series = self.live.entry(pid).or_default();
                if series.back().is_some_and(|&(then, _)| now - then > 1.5) {
                    series.clear();
                }
                series.push_back((now, ticks));
                while series.len() > 2 && series[1].0 <= now - LIVE_WINDOW {
                    series.pop_front();
                }
                let (then, before) = series[0];
                let elapsed = now - then;
                // Too short a look would jump by steps of several percent.
                let busy = ticks.saturating_sub(before) as f64 / ticks_per_second;
                (elapsed >= 0.3).then(|| (pid, 100.0 * busy / elapsed))
            })
            .collect()
    }

    /// Bring the memory figures and the clock of a table up to date.
    pub fn refresh(table: &mut ProcessTable) {
        let meminfo = sys::read("/proc/meminfo");
        let memory = parse::meminfo(&meminfo);
        let value = |key: &str| memory.get(key).copied().unwrap_or(0);
        table.mem_used = value("MemTotal").saturating_sub(value("MemAvailable"));
        table.mem_total = value("MemTotal");
        table.swap_used = value("SwapTotal").saturating_sub(value("SwapFree"));
        table.swap_total = value("SwapTotal");
        let local = sys::local_time();
        table.clock = format!(
            "{:02}:{:02}:{:02}",
            local.tm_hour, local.tm_min, local.tm_sec
        );
    }

    pub fn collect(&mut self, now: f64) -> ProcessTable {
        let meminfo = sys::read("/proc/meminfo");
        let memory = parse::meminfo(&meminfo);
        let value = |key: &str| memory.get(key).copied().unwrap_or(0);
        let (samples, running) = self.samples(now);
        let total = samples.len();
        let processes = samples
            .into_iter()
            .take(ROWS)
            .map(|s| self.describe(s))
            .collect();
        let local = sys::local_time();
        ProcessTable {
            clock: format!(
                "{:02}:{:02}:{:02}",
                local.tm_hour, local.tm_min, local.tm_sec
            ),
            mem_used: value("MemTotal").saturating_sub(value("MemAvailable")),
            mem_total: value("MemTotal"),
            swap_used: value("SwapTotal").saturating_sub(value("SwapFree")),
            swap_total: value("SwapTotal"),
            processes,
            total,
            running,
        }
    }
}
