//! htop-like data: per-core usage, memory and swap, top processes.

use std::collections::HashMap;

use status_screen::data::{Core, Process, ProcessTable};
use status_screen::parse::{self, CpuTicks};

use super::sys;

/// More rows than any phone screen can show.
const ROWS: usize = 64;

struct Sample {
    pid: u32,
    cpu: f64,
    rss: u64,
    comm: String,
}

#[derive(Default)]
pub struct Processes {
    last_cores: HashMap<usize, CpuTicks>,
    last_ticks: HashMap<u32, u64>,
    last_time: Option<f64>,
    users: HashMap<u32, String>,
}

impl Processes {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the last sample is too old to compute CPU figures from.
    pub fn needs_warm_up(&self, now: f64) -> bool {
        self.last_time.is_none_or(|then| now - then > 10.0)
    }

    fn cores(&mut self, stat: &str) -> Vec<Core> {
        parse::core_cpus(stat)
            .into_iter()
            .map(|(number, ticks)| {
                let previous = self.last_cores.insert(number, ticks);
                let usage = previous.and_then(|p| ticks.busy_since(p)).unwrap_or(0.0);
                let khz = sys::read_int(&format!(
                    "/sys/devices/system/cpu/cpu{number}/cpufreq/scaling_cur_freq"
                ));
                Core {
                    number,
                    usage,
                    freq: khz.max(0) as u64 / 1000,
                }
            })
            .collect()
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
            cores: self.cores(&sys::read("/proc/stat")),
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
