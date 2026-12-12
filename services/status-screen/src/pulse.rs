//! State of the live page: what was measured, and where the animation is. No
//! drawing and no I/O.

use std::collections::VecDeque;

use crate::data::{Battery, ProcessTable};

/// Seconds between two readings of the fast counters.
pub const FAST_STEP: f64 = 0.1;
/// Seconds between two points of the graphs, recorded even while the panel is off.
pub const RECORD_STEP: f64 = 1.0;
/// Seconds shown by the scrolling graphs.
pub const SPAN: f64 = 300.0;
/// The graphs end this far in the past, so that there is always a reading on
/// both sides of their right edge.
pub const LAG: f64 = 1.0;
/// Time constant of the gauges, in seconds.
const EASE: f64 = 0.12;
/// How fast a peak mark falls back, in full gauges per second.
const FALL: f64 = 0.25;
/// Seconds a peak mark stays in place before falling.
const HOLD: f64 = 0.8;

#[derive(Clone, Copy, Debug)]
pub struct CoreReading {
    pub number: usize,
    /// 0 to 1.
    pub usage: f64,
    /// Megahertz, 0 when unknown.
    pub freq: u64,
    pub max_freq: u64,
}

/// What is read ten times a second.
#[derive(Clone, Debug, Default)]
pub struct Fast {
    pub cores: Vec<CoreReading>,
    /// Whole processor, 0 to 1.
    pub cpu: f64,
}

/// What is read once a second.
#[derive(Clone, Debug)]
pub struct Slow {
    pub clock: String,
    /// Seconds within the minute, with decimals.
    pub second: f64,
    pub uptime: String,
    pub battery: Battery,
    pub temps: Vec<(&'static str, Option<f64>)>,
    /// Interrupts and context switches per second.
    pub interrupts: f64,
    pub switches: f64,
    /// Flash memory, bytes per second.
    pub read: f64,
    pub written: f64,
    pub running: usize,
    pub tasks: usize,
}

/// (time, value) readings of the last `SPAN` seconds.
#[derive(Default)]
pub struct Series {
    points: VecDeque<(f64, f64)>,
}

impl Series {
    pub fn push(&mut self, time: f64, value: f64) {
        // A long hole would be drawn as a straight line.
        if self
            .points
            .back()
            .is_some_and(|&(last, _)| time - last > 5.0 || time < last)
        {
            self.points.clear();
        }
        self.points.push_back((time, value));
        while self
            .points
            .get(1)
            .is_some_and(|&(second, _)| second < time - SPAN - 1.0)
        {
            self.points.pop_front();
        }
    }

    /// Average of the readings from `time` on, 0 without any.
    pub fn mean_since(&self, time: f64) -> f64 {
        let recent = self.points.iter().rev().take_while(|(t, _)| *t >= time);
        let (sum, count) = recent.fold((0.0, 0), |(sum, n), (_, v)| (sum + v, n + 1));
        sum / f64::from(count.max(1))
    }

    pub fn max(&self) -> f64 {
        self.points.iter().fold(0.0, |max, &(_, v)| v.max(max))
    }

    /// The values at `count` instants evenly spread from `start` to `end`,
    /// interpolated; `None` before the first reading.
    pub fn resample(&self, start: f64, end: f64, count: usize) -> Vec<Option<f64>> {
        let step = (end - start) / (count.max(2) - 1) as f64;
        let mut next = 0;
        (0..count)
            .map(|i| {
                let time = start + step * i as f64;
                while next < self.points.len() && self.points[next].0 <= time {
                    next += 1;
                }
                let after = self.points.get(next);
                let before = next.checked_sub(1).and_then(|i| self.points.get(i));
                match (before, after) {
                    (Some(&(t0, v0)), Some(&(t1, v1))) => {
                        let part = ((time - t0) / (t1 - t0).max(1e-6)).clamp(0.0, 1.0);
                        // Smooth corners rather than a zigzag.
                        let part = part * part * (3.0 - 2.0 * part);
                        Some(v0 + (v1 - v0) * part)
                    }
                    (Some(&(_, value)), None) => Some(value),
                    _ => None,
                }
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Gauge {
    /// What the gauge shows now, easing towards `target`.
    pub shown: f64,
    target: f64,
    pub peak: f64,
    held: f64,
}

impl Gauge {
    fn advance(&mut self, dt: f64) {
        self.shown += (self.target - self.shown) * (1.0 - (-dt / EASE).exp());
        if self.shown >= self.peak {
            (self.peak, self.held) = (self.shown, HOLD);
        } else if self.held > 0.0 {
            self.held -= dt;
        } else {
            self.peak = (self.peak - FALL * dt).max(self.shown);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CoreGauge {
    pub number: usize,
    pub usage: Gauge,
    /// Frequency, megahertz.
    pub mhz: u64,
    /// One of the fast cores.
    pub big: bool,
}

/// Rows of the process table that are animated, more than the screen can show.
const TABLE_ROWS: usize = 24;

/// A row of the process table on its way to its place.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// Rank at the last ranking, its place in `Table::data`.
    pub index: usize,
    pub pid: u32,
    /// Where it is drawn, in rows from the top.
    pub place: f64,
    /// Latest reading, percent of one core.
    pub cpu: f64,
    /// Part of one core shown by its bar, easing towards `cpu`.
    pub share: f64,
    /// Its bar or figure changed at the last `advance`.
    pub changed: bool,
    /// (bar width, figure) as last seen, to tell whether that happened.
    seen: (i64, i64),
}

impl Row {
    fn looks(&self) -> (i64, i64) {
        // About the width of the screen in pixels, and tenths of a percent.
        (
            (self.share * 656.0).round() as i64,
            (self.cpu * 10.0).round() as i64,
        )
    }
}

pub struct Table {
    pub data: ProcessTable,
    pub rows: Vec<Row>,
    /// Ranked again since the last `advance`.
    ranked: bool,
}

impl Table {
    /// Move rows and bars on. Returns whether any row changed place.
    fn advance(&mut self, dt: f64) -> bool {
        let ease = 1.0 - (-dt / EASE).exp();
        let approach = |value: &mut f64, target: f64, close: f64| {
            *value += (target - *value) * ease;
            if (*value - target).abs() < close {
                *value = target;
            }
        };
        let mut moved = std::mem::take(&mut self.ranked);
        for row in &mut self.rows {
            let place = row.place;
            approach(&mut row.place, row.index as f64, 0.02);
            approach(&mut row.share, (row.cpu / 100.0).clamp(0.0, 1.0), 0.003);
            moved |= row.place != place;
            let looks = row.looks();
            row.changed = looks != row.seen;
            row.seen = looks;
        }
        moved
    }
}

#[derive(Default)]
pub struct Pulse {
    pub cores: Vec<CoreGauge>,
    pub cpu: Gauge,
    pub cpu_series: Series,
    pub rx_series: Series,
    pub tx_series: Series,
    pub slow: Option<Slow>,
    /// When `slow` was read.
    slow_at: f64,
    /// Turns of the scanner ring, its speed follows the load.
    pub sweep: f64,
    pub table: Option<Table>,
    /// Rows changed place at the last `advance`.
    pub table_moved: bool,
    /// Frames really shown per second, set by whoever draws them.
    pub fps: f64,
    /// Seconds of animation, for the waves.
    pub time: f64,
    last: Option<f64>,
}

impl Pulse {
    pub fn push(&mut self, fast: Fast) {
        let fastest = fast.cores.iter().map(|c| c.max_freq).max().unwrap_or(0);
        let slowest = fast.cores.iter().map(|c| c.max_freq).min().unwrap_or(0);
        let same = self.cores.len() == fast.cores.len()
            && self
                .cores
                .iter()
                .zip(&fast.cores)
                .all(|(a, b)| a.number == b.number);
        if !same {
            self.cores = fast
                .cores
                .iter()
                .map(|c| CoreGauge {
                    number: c.number,
                    usage: Gauge::default(),
                    mhz: 0,
                    big: false,
                })
                .collect();
        }
        for (gauge, core) in self.cores.iter_mut().zip(&fast.cores) {
            gauge.usage.target = core.usage.clamp(0.0, 1.0);
            gauge.mhz = core.freq;
            gauge.big = fastest > slowest && core.max_freq == fastest;
        }
        self.cpu.target = fast.cpu.clamp(0.0, 1.0);
    }

    /// One point of the graphs: processor use (0 to 1) and bytes per second,
    /// averaged since the previous one.
    pub fn record(&mut self, now: f64, cpu: f64, rx: f64, tx: f64) {
        self.cpu_series.push(now, cpu);
        self.rx_series.push(now, rx);
        self.tx_series.push(now, tx);
    }

    pub fn set_slow(&mut self, now: f64, slow: Slow) {
        (self.slow, self.slow_at) = (Some(slow), now);
    }

    /// Seconds of the wall clock within the minute, at the frame being drawn.
    pub fn second(&self) -> f64 {
        self.slow.as_ref().map_or(0.0, |s| {
            (s.second + (self.time_of_frame() - self.slow_at).max(0.0)) % 60.0
        })
    }

    /// A new ranking of the processes: rows known before keep their place and
    /// their latest reading, and move from there.
    pub fn set_table(&mut self, data: ProcessTable) {
        let before = self.table.take().map(|t| t.rows).unwrap_or_default();
        // Newcomers rise from below the screen instead of landing on a row
        // that has not left yet.
        let first = before.is_empty();
        let rows = data
            .processes
            .iter()
            .take(TABLE_ROWS)
            .enumerate()
            .map(|(index, p)| {
                let old = before.iter().find(|r| r.pid == p.pid);
                let cpu = old.map_or(p.cpu, |r| r.cpu);
                Row {
                    index,
                    pid: p.pid,
                    place: old.map_or(
                        if first {
                            index as f64
                        } else {
                            TABLE_ROWS as f64
                        },
                        |r| r.place,
                    ),
                    cpu,
                    share: old.map_or((cpu / 100.0).clamp(0.0, 1.0), |r| r.share),
                    changed: true,
                    seen: (-1, -1),
                }
            })
            .collect();
        self.table = Some(Table {
            data,
            rows,
            ranked: true,
        });
    }

    /// Processes whose row is to be kept up to date.
    pub fn row_pids(&self) -> Vec<u32> {
        let rows = self.table.iter().flat_map(|t| &t.rows);
        rows.map(|r| r.pid).collect()
    }

    /// Fresh readings, percent of one core, for some of the rows.
    pub fn set_row_cpu(&mut self, readings: &[(u32, f64)]) {
        for row in self.table.iter_mut().flat_map(|t| &mut t.rows) {
            if let Some(&(_, cpu)) = readings.iter().find(|(pid, _)| *pid == row.pid) {
                row.cpu = cpu;
            }
        }
    }

    /// Instant of the last `advance`.
    pub fn time_of_frame(&self) -> f64 {
        self.last.unwrap_or(0.0)
    }

    /// Move the animation to `now`.
    pub fn advance(&mut self, now: f64) {
        // After a pause, jump to the current values instead of creeping there.
        let dt = match self.last.replace(now) {
            Some(last) if now - last < 0.5 => (now - last).max(0.0),
            _ => 10.0,
        };
        for core in &mut self.cores {
            core.usage.advance(dt);
        }
        self.cpu.advance(dt);
        self.table_moved = self.table.as_mut().is_some_and(|t| t.advance(dt));
        let dt = dt.min(0.1);
        self.sweep = (self.sweep + dt * (0.12 + 0.9 * self.cpu.shown)).fract();
        self.time += dt;
    }

    /// The screen goes off: the gauges restart, the graphs go on.
    pub fn clear(&mut self) {
        *self = Self {
            cpu_series: std::mem::take(&mut self.cpu_series),
            rx_series: std::mem::take(&mut self.rx_series),
            tx_series: std::mem::take(&mut self.tx_series),
            fps: self.fps,
            ..Self::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Process;

    fn fast(usage: f64) -> Fast {
        let core = |number, max_freq| CoreReading {
            number,
            usage,
            freq: max_freq / 2,
            max_freq,
        };
        Fast {
            cores: vec![core(0, 1690), core(6, 2184)],
            cpu: usage,
        }
    }

    #[test]
    fn gauges_ease_and_peaks_hold_then_fall() {
        let mut pulse = Pulse::default();
        pulse.push(fast(1.0));
        pulse.advance(0.0);
        assert!(pulse.cpu.shown > 0.99);
        pulse.push(fast(0.0));
        pulse.advance(0.1);
        assert!((0.3..0.6).contains(&pulse.cpu.shown));
        assert!(pulse.cpu.peak > 0.99);
        for i in 2..20 {
            pulse.advance(f64::from(i) * 0.1);
        }
        assert!(pulse.cpu.shown < 0.01);
        assert!((0.6..0.9).contains(&pulse.cpu.peak));
        assert_eq!(pulse.cores.iter().filter(|c| c.big).count(), 1);
        assert_eq!(pulse.cores[1].mhz, 1092);
        pulse.record(2.0, 0.5, 1.0, 2.0);
        pulse.clear();
        assert!(pulse.cores.is_empty());
        assert_eq!(pulse.cpu_series.max(), 0.5);
    }

    #[test]
    fn rows_slide_to_their_new_rank() {
        let table = |order: [(u32, f64); 2]| ProcessTable {
            clock: String::new(),
            mem_used: 0,
            mem_total: 0,
            swap_used: 0,
            swap_total: 0,
            processes: order
                .map(|(pid, cpu)| Process {
                    pid,
                    user: String::new(),
                    cpu,
                    rss: 0,
                    command: String::new(),
                    kernel: false,
                })
                .to_vec(),
            total: 2,
            running: 1,
        };
        let mut pulse = Pulse::default();
        pulse.set_table(table([(1, 50.0), (2, 10.0)]));
        pulse.advance(0.0);
        pulse.set_table(table([(2, 90.0), (1, 5.0)]));
        pulse.advance(0.033);
        let rows = &pulse.table.as_ref().unwrap().rows;
        assert!(pulse.table_moved);
        assert!(rows[0].pid == 2 && rows[0].place > 0.5 && rows[0].share < 0.5);
        for i in 2..40 {
            pulse.advance(f64::from(i) * 0.033);
        }
        let rows = &pulse.table.as_ref().unwrap().rows;
        assert!(!pulse.table_moved);
        // A row ranked again keeps its latest reading.
        assert_eq!((rows[0].place, rows[0].share), (0.0, 0.1));
        // A fresh reading moves the bar, not the row.
        pulse.set_row_cpu(&[(1, 80.0), (99, 1.0)]);
        pulse.advance(1.32);
        assert!(!pulse.table_moved);
        let rows = &pulse.table.as_ref().unwrap().rows;
        assert!(rows[1].changed && !rows[0].changed);
        assert!(rows[1].share > 0.5 && rows[1].share < 0.8);
        assert_eq!(pulse.row_pids(), [2, 1]);
        // A newcomer starts below the screen, the others where they were.
        pulse.set_table(table([(3, 70.0), (2, 1.0)]));
        let rows = &pulse.table.as_ref().unwrap().rows;
        assert_eq!((rows[0].place, rows[1].place), (TABLE_ROWS as f64, 0.0));
    }

    #[test]
    fn series_interpolates_and_forgets() {
        let mut series = Series::default();
        series.push(10.0, 0.0);
        series.push(10.5, 1.0);
        let values = series.resample(9.5, 10.5, 5);
        assert_eq!(values, [None, None, Some(0.0), Some(0.5), Some(1.0)]);
        series.push(100.0, 0.25);
        assert_eq!(series.max(), 0.25);
        series.push(100.5, 0.75);
        assert_eq!(series.mean_since(99.0), 0.5);
        assert_eq!(series.mean_since(100.2), 0.75);
        assert_eq!(series.mean_since(200.0), 0.0);
        for i in 0..5000 {
            series.push(100.0 + f64::from(i) * 0.1, 0.0);
        }
        assert!(series.points.len() < 3100);
        assert!(series.points.front().is_some_and(|p| p.0 > 250.0));
    }
}
