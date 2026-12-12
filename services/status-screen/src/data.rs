//! Snapshots handed to the painter.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChargeState {
    Paused,
    Charging,
    Full,
    Discharging,
}

#[derive(Clone, Debug)]
pub struct Battery {
    /// Percent.
    pub capacity: i64,
    pub state: ChargeState,
    /// Volts.
    pub voltage: f64,
    /// Milliamps, negative while discharging.
    pub current: i64,
    /// Degrees Celsius.
    pub temp: f64,
}

#[derive(Clone, Debug)]
pub struct Network {
    pub ssid: String,
    pub ip: String,
    /// Link quality, 0 to 1.
    pub signal: f64,
    /// Bytes per second.
    pub rx: f64,
    pub tx: f64,
}

#[derive(Clone, Debug)]
pub struct Disk {
    pub mount: String,
    pub used: u64,
    pub total: u64,
    pub free: u64,
}

#[derive(Clone, Debug)]
pub struct System {
    /// Percent.
    pub cpu: f64,
    pub cpus: usize,
    /// Labelled sensors, `None` when the thermal zone does not exist.
    pub temps: Vec<(&'static str, Option<f64>)>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
}

#[derive(Clone, Debug)]
pub struct Status {
    pub time: String,
    pub clock: String,
    pub date: String,
    pub host: String,
    pub uptime: String,
    pub battery: Battery,
    pub network: Network,
    pub system: System,
    pub services: Vec<(String, bool)>,
}

#[derive(Clone, Debug)]
pub struct Core {
    pub number: usize,
    /// Percent.
    pub usage: f64,
    /// Megahertz, 0 when unknown.
    pub freq: u64,
}

#[derive(Clone, Debug)]
pub struct Process {
    pub pid: u32,
    pub user: String,
    /// Percent of one core.
    pub cpu: f64,
    /// Resident memory, bytes.
    pub rss: u64,
    pub command: String,
    pub kernel: bool,
}

#[derive(Clone, Debug)]
pub struct ProcessTable {
    pub clock: String,
    pub cores: Vec<Core>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    /// The busiest processes first, only as many as a screen can show.
    pub processes: Vec<Process>,
    /// Number of processes on the system.
    pub total: usize,
    pub running: usize,
}
