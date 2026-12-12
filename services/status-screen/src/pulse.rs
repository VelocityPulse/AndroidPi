//! State of the live page: what was measured, and where the animation is. No
//! drawing and no I/O.

use std::collections::VecDeque;

use crate::data::Battery;

/// Seconds between two readings of the fast counters.
pub const FAST_STEP: f64 = 0.1;
/// Seconds shown by the scrolling graphs.
pub const SPAN: f64 = 30.0;
/// The graphs end this far in the past, so that there is always a reading on
/// both sides of their right edge.
pub const LAG: f64 = 0.15;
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
    /// Bytes per second.
    pub rx: f64,
    pub tx: f64,
}

/// What is read once a second.
#[derive(Clone, Debug)]
pub struct Slow {
    pub clock: String,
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
        // A hole (the screen was off) would be drawn as a straight line.
        if self
            .points
            .back()
            .is_some_and(|&(last, _)| time - last > 1.0 || time < last)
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
    /// Frequency as a part of the highest one of that core.
    pub speed: Gauge,
    /// One of the fast cores.
    pub big: bool,
}

#[derive(Default)]
pub struct Pulse {
    pub cores: Vec<CoreGauge>,
    pub cpu: Gauge,
    pub cpu_series: Series,
    pub rx_series: Series,
    pub tx_series: Series,
    pub slow: Option<Slow>,
    /// Turns of the scanner ring, its speed follows the load.
    pub sweep: f64,
    /// Seconds of animation, for the waves.
    pub time: f64,
    last: Option<f64>,
}

impl Pulse {
    pub fn push(&mut self, now: f64, fast: Fast) {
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
                    speed: Gauge::default(),
                    big: false,
                })
                .collect();
        }
        for (gauge, core) in self.cores.iter_mut().zip(&fast.cores) {
            gauge.usage.target = core.usage.clamp(0.0, 1.0);
            gauge.speed.target = core.freq as f64 / core.max_freq.max(1) as f64;
            gauge.big = fastest > slowest && core.max_freq == fastest;
        }
        self.cpu.target = fast.cpu.clamp(0.0, 1.0);
        self.cpu_series.push(now, self.cpu.target);
        self.rx_series.push(now, fast.rx);
        self.tx_series.push(now, fast.tx);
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
            core.speed.advance(dt);
        }
        self.cpu.advance(dt);
        let dt = dt.min(0.1);
        self.sweep = (self.sweep + dt * (0.12 + 0.9 * self.cpu.shown)).fract();
        self.time += dt;
    }

    /// Forget everything but the animation clock: the screen goes off.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            rx: 10.0,
            tx: 0.0,
        }
    }

    #[test]
    fn gauges_ease_and_peaks_hold_then_fall() {
        let mut pulse = Pulse::default();
        pulse.push(0.0, fast(1.0));
        pulse.advance(0.0);
        assert!(pulse.cpu.shown > 0.99);
        pulse.push(0.1, fast(0.0));
        pulse.advance(0.1);
        assert!((0.3..0.6).contains(&pulse.cpu.shown));
        assert!(pulse.cpu.peak > 0.99);
        for i in 2..20 {
            pulse.advance(f64::from(i) * 0.1);
        }
        assert!(pulse.cpu.shown < 0.01);
        assert!((0.6..0.9).contains(&pulse.cpu.peak));
        assert_eq!(pulse.cores.iter().filter(|c| c.big).count(), 1);
        assert!((pulse.cores[1].speed.shown - 0.5).abs() < 1e-3);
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
        for i in 0..500 {
            series.push(100.0 + f64::from(i) * 0.1, 0.0);
        }
        assert!(series.points.len() < 320);
    }
}
