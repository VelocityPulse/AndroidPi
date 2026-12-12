//! User-facing text. The device screens of this project are in English.

pub const BATTERY: &str = "Battery";
pub const NETWORK: &str = "NETWORK";
pub const SERVICES: &str = "SERVICES";
pub const CHARGING: &str = "Charging";
pub const DISCHARGING: &str = "On battery";
pub const PAUSED: &str = "Charging paused";
pub const FULL: &str = "Full";
pub const NO_WIFI: &str = "Wi-Fi not connected";
pub const BIG_CORES: &str = "Big cores";
pub const LITTLE_CORES: &str = "Little cores";
pub const GPU: &str = "GPU";
pub const MEMORY: &str = "Memory";
pub const PROCESSOR: &str = "Processor";
pub const HISTORY: &str = "LAST 6 HOURS";
pub const HINT: &str = "Swipe: page · Long press: power";
pub const POWER_MENU: &str = "Power";
pub const POWER_MENU_HELP: &str = "Tap a choice, or volume then power";
pub const POWEROFF: &str = "Power off";
pub const REBOOT: &str = "Reboot";
pub const CANCEL: &str = "Cancel";
pub const POWEROFF_NOW: &str = "Powering off…";
pub const REBOOT_NOW: &str = "Rebooting…";
pub const REBOOT_WAIT: &str = "The server will be back in about 4 minutes";
pub const POWEROFF_WAIT: &str = "Hold power to turn it back on";
pub const PROCESSES: &str = "Processes";
pub const CORES: &str = "CORES";
pub const CORES_LEGEND: &str = "columns: load · under: GHz";
pub const FPS: &str = "fps";
pub const LOAD_AND_HEAT: &str = "PROCESSOR AND HEAT · 6 H";
pub const LAST_MINUTES: &str = "last 5 min";
pub const REACTOR_LEGEND: &str = "bars: load · around: GHz";
pub const SWAP: &str = "Swap";
pub const SWAP_OFF: &str = "off";
pub const COL_PID: &str = "PID";
pub const COL_USER: &str = "USER";
pub const COL_CPU: &str = "CPU%";
pub const COL_MEM: &str = "MEM";
pub const COL_CMD: &str = "COMMAND";
pub const DAYS: &str = "d";

pub const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub fn charge_range(low: i64, high: i64) -> String {
    format!("kept at {low}–{high}%")
}

pub fn cores(cpus: usize) -> String {
    format!("{cpus} cores")
}

pub fn disk(mount: &str) -> String {
    format!("Disk {mount}")
}

pub fn up(uptime: &str) -> String {
    format!("up {uptime}")
}

pub fn free(free: &str) -> String {
    format!("{free} free")
}

pub fn sleep_soon(seconds: u64) -> String {
    format!("Sleep in {seconds} s · tap to stay awake")
}

pub fn tasks(total: usize, running: usize) -> String {
    format!("{total} processes · {running} running")
}

pub const PULSE: &str = "Pulse";
pub const LOAD: &str = "LOAD";
pub const CPU_GRAPH: &str = "PROCESSOR · LAST 5 MIN";
pub const NET_GRAPH: &str = "NETWORK · 5 MIN";
pub const BATTERY_TITLE: &str = "BATTERY";
pub const INTERRUPTS: &str = "IRQ / s";
pub const SWITCHES: &str = "SWITCH / s";
pub const FLASH: &str = "FLASH / s";
pub const RUNNING: &str = "RUNNING";
pub const HEAT_STRIP: &str = "PROCESSOR HEAT · LAST 6 H";

pub fn peak(value: &str) -> String {
    format!("peak {value}")
}

pub fn slow_cores(count: usize) -> String {
    format!("{count} slow")
}

pub fn fast_cores(count: usize) -> String {
    format!("+ {count} fast")
}

pub fn from_battery(watts: f64) -> String {
    format!("{watts:.2} W out")
}

pub fn into_battery(watts: f64) -> String {
    format!("{watts:.2} W in")
}

pub fn frame_cost(frames: f64, milliseconds: f64) -> String {
    format!("{frames:.0} frames/s · {milliseconds:.1} ms each")
}
