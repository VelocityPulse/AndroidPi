//! Per-core usage over a short sliding window. The kernel counts in hundredths
//! of a second: measured over 0.1 s alone, a gauge would jump by 10% steps.

use std::collections::VecDeque;

use crate::parse::CpuTicks;

/// Seconds of activity behind each figure.
const WINDOW: f64 = 0.5;
/// Samples further apart than this are not worth averaging with newer ones.
const STALE: f64 = 1.5;

#[derive(Default)]
pub struct CoreWindow {
    samples: VecDeque<(f64, Vec<(usize, CpuTicks)>)>,
}

impl CoreWindow {
    /// Record a sample; returns (core number, busy percentage) for each core.
    pub fn push(&mut self, now: f64, ticks: Vec<(usize, CpuTicks)>) -> Vec<(usize, f64)> {
        self.samples.push_back((now, ticks));
        // Keep the newest sample that is at least one window old.
        while self.samples.len() > 2
            && (self.samples[1].0 <= now - WINDOW + 1e-3
                || self.samples[1].0 - self.samples[0].0 > STALE)
        {
            self.samples.pop_front();
        }
        let oldest = &self.samples[0].1;
        let newest = &self.samples[self.samples.len() - 1].1;
        newest
            .iter()
            .map(|&(number, ticks)| {
                // Cores can go offline: match them by number.
                let before = oldest.iter().find(|(n, _)| *n == number);
                let usage = before.and_then(|&(_, b)| ticks.busy_since(b));
                (number, usage.unwrap_or(0.0))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(idle: u64, total: u64) -> Vec<(usize, CpuTicks)> {
        vec![(0, CpuTicks { idle, total })]
    }

    #[test]
    fn averages_over_the_window() {
        let mut window = CoreWindow::default();
        assert_eq!(window.push(0.0, sample(0, 0)), [(0, 0.0)]);
        // Busy for the first tenth of a second, idle afterwards.
        assert_eq!(window.push(0.1, sample(0, 10)), [(0, 100.0)]);
        for i in 2..=5 {
            window.push(i as f64 * 0.1, sample((i - 1) * 10, i * 10));
        }
        assert_eq!(window.samples.len(), 6);
        assert_eq!(window.push(0.6, sample(50, 60)), [(0, 0.0)]);
    }

    #[test]
    fn forgets_stale_samples() {
        let mut window = CoreWindow::default();
        window.push(0.0, sample(0, 0));
        window.push(60.0, sample(100, 100));
        assert_eq!(window.push(60.1, sample(100, 110)), [(0, 100.0)]);
    }
}
