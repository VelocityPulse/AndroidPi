//! Parsers for the /proc files.

use std::collections::HashMap;

/// Idle and total ticks of one `cpu` line of /proc/stat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CpuTicks {
    pub idle: u64,
    pub total: u64,
}

impl CpuTicks {
    /// Busy percentage since `previous`, `None` if no time has passed.
    pub fn busy_since(self, previous: CpuTicks) -> Option<f64> {
        let total = self.total.checked_sub(previous.total).filter(|&t| t > 0)?;
        let idle = self.idle.saturating_sub(previous.idle);
        Some((100.0 * (1.0 - idle as f64 / total as f64)).max(0.0))
    }
}

fn ticks<'a>(fields: impl Iterator<Item = &'a str>) -> Option<CpuTicks> {
    let values: Vec<u64> = fields.filter_map(|f| f.parse().ok()).collect();
    // idle and iowait are the 4th and 5th columns.
    let idle = values.get(3)? + values.get(4)?;
    Some(CpuTicks {
        idle,
        total: values.iter().sum(),
    })
}

/// The aggregated `cpu` line.
pub fn total_cpu(stat: &str) -> Option<CpuTicks> {
    ticks(stat.lines().next()?.split_whitespace().skip(1))
}

/// The `cpuN` lines, as (core number, ticks).
pub fn core_cpus(stat: &str) -> Vec<(usize, CpuTicks)> {
    stat.lines()
        .skip(1)
        .take_while(|line| line.starts_with("cpu"))
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let number = fields.next()?.strip_prefix("cpu")?.parse().ok()?;
            Some((number, ticks(fields)?))
        })
        .collect()
}

/// /proc/meminfo, in bytes.
pub fn meminfo(text: &str) -> HashMap<&str, u64> {
    text.lines()
        .filter_map(|line| {
            let (key, value) = line.split_once(':')?;
            let kib: u64 = value.split_whitespace().next()?.parse().ok()?;
            Some((key, kib * 1024))
        })
        .collect()
}

/// The fields of /proc/PID/stat used by the process table.
#[derive(Debug, PartialEq, Eq)]
pub struct PidStat<'a> {
    pub comm: &'a str,
    pub state: char,
    /// User and system time.
    pub ticks: u64,
    pub rss_pages: u64,
}

pub fn pid_stat(stat: &str) -> Option<PidStat<'_>> {
    // The command name is between parentheses and may contain both spaces and
    // parentheses, hence the first "(" and the last ")".
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    let comm = stat.get(open + 1..close)?;
    let fields: Vec<&str> = stat.get(close + 1..)?.split_whitespace().collect();
    let number = |i: usize| fields.get(i).and_then(|f| f.parse::<u64>().ok());
    Some(PidStat {
        comm,
        state: fields.first()?.chars().next()?,
        ticks: number(11)? + number(12)?,
        rss_pages: number(21)?,
    })
}

/// Real user id from /proc/PID/status.
pub fn status_uid(status: &str) -> Option<u32> {
    status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// Command line from /proc/PID/cmdline. Arguments are NUL separated and may
/// contain newlines or tabs, which would break the one-line table rows.
pub fn command_line(cmdline: &[u8]) -> String {
    String::from_utf8_lossy(cmdline)
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Link quality of `interface` from /proc/net/wireless.
pub fn wireless_quality(wireless: &str, interface: &str) -> Option<f64> {
    wireless.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(interface)?.strip_prefix(':')?;
        rest.split_whitespace().nth(1)?.parse().ok()
    })
}

/// First number of the /proc/stat line starting with `key`.
pub fn stat_counter(stat: &str, key: &str) -> Option<u64> {
    stat.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        (fields.next() == Some(key)).then(|| fields.next()?.parse().ok())?
    })
}

/// Bytes read from and written to `device` since boot, from /proc/diskstats.
pub fn disk_bytes(diskstats: &str, device: &str) -> Option<(u64, u64)> {
    diskstats.lines().find_map(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.get(2) != Some(&device) {
            return None;
        }
        // Sectors of /proc/diskstats are always 512 bytes.
        let bytes = |i: usize| Some(fields.get(i)?.parse::<u64>().ok()? * 512);
        Some((bytes(5)?, bytes(9)?))
    })
}

/// (path, name) of the event devices whose name is in `names`, from
/// /proc/bus/input/devices.
pub fn input_devices(devices: &str, names: &[&str]) -> Vec<(String, String)> {
    let mut name = "";
    let mut found = Vec::new();
    for line in devices.lines() {
        if let Some(value) = line.strip_prefix("N: Name=") {
            name = value.trim_matches('"');
        } else if let Some(handlers) = line.strip_prefix("H: Handlers=")
            && names.contains(&name)
        {
            for handler in handlers
                .split_whitespace()
                .filter(|h| h.starts_with("event"))
            {
                found.push((format!("/dev/input/{handler}"), name.to_string()));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAT: &str = "cpu  100 0 100 700 100 0 0 0 0 0\n\
                        cpu0 50 0 50 350 50 0 0 0 0 0\n\
                        cpu1 50 0 50 350 50 0 0 0 0 0\n\
                        intr 12345\n";

    #[test]
    fn cpu_lines() {
        let total = total_cpu(STAT).unwrap();
        assert_eq!(
            total,
            CpuTicks {
                idle: 800,
                total: 1000
            }
        );
        assert_eq!(core_cpus(STAT).len(), 2);
        let later = CpuTicks {
            idle: 850,
            total: 1200,
        };
        assert_eq!(later.busy_since(total), Some(75.0));
        assert_eq!(total.busy_since(total), None);
    }

    #[test]
    fn pid_stat_with_tricky_name() {
        let stat = "42 (a) b) R 1 42 42 0 -1 4194304 1 0 0 0 7 5 0 0 20 0 1 0 100 1000 321 0";
        assert_eq!(
            pid_stat(stat),
            Some(PidStat {
                comm: "a) b",
                state: 'R',
                ticks: 12,
                rss_pages: 321
            })
        );
    }

    #[test]
    fn command_line_is_one_line() {
        assert_eq!(
            command_line(b"sh\0-c\0echo a\necho\tb\0"),
            "sh -c echo a echo b"
        );
    }

    #[test]
    fn wireless() {
        let text = "Inter-| sta-|   Quality\n face | tus | link level noise\n wlan0: 0000   54.  -56.  -256\n";
        assert_eq!(wireless_quality(text, "wlan0"), Some(54.0));
        assert_eq!(wireless_quality(text, "wlan1"), None);
    }

    #[test]
    fn event_devices() {
        let text = "I: Bus=0019\nN: Name=\"gpio_keys\"\nH: Handlers=kbd event0\n\nN: Name=\"other\"\nH: Handlers=event1\n";
        assert_eq!(
            input_devices(text, &["gpio_keys"]),
            [("/dev/input/event0".to_string(), "gpio_keys".to_string())]
        );
    }

    #[test]
    fn counters_and_flash() {
        assert_eq!(stat_counter(STAT, "intr"), Some(12345));
        assert_eq!(stat_counter(STAT, "ctxt"), None);
        let text = " 179 0 mmcblk0 10 0 8 7 3 0 16 9 0 1 2\n";
        assert_eq!(disk_bytes(text, "mmcblk0"), Some((4096, 8192)));
        assert_eq!(disk_bytes(text, "mmcblk0p1"), None);
    }

    #[test]
    fn memory_and_uid() {
        assert_eq!(meminfo("MemTotal:  2 kB\n")["MemTotal"], 2048);
        assert_eq!(status_uid("Name:\tx\nUid:\t1000\t1000\n"), Some(1000));
    }
}
