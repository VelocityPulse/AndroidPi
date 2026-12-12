//! Battery, CPU load and temperature over the last hours. The file format is the
//! one of the former Python daemon, so the curves survive the switch.

use std::collections::VecDeque;

use serde_json::{Value, json};

/// Seconds between two samples.
pub const STEP: f64 = 60.0;
/// 6 hours at one sample per minute.
pub const LEN: usize = 360;

#[derive(Default)]
pub struct History {
    pub battery: VecDeque<f64>,
    pub cpu: VecDeque<f64>,
    pub cpu_temp: VecDeque<f64>,
}

pub fn push(series: &mut VecDeque<f64>, value: f64) {
    if series.len() == LEN {
        series.pop_front();
    }
    series.push_back(value);
}

impl History {
    /// Reload a saved history, unless it is older than the whole window.
    pub fn from_json(text: &str, now: f64) -> Self {
        let mut history = Self::default();
        let Ok(saved) = serde_json::from_str::<Value>(text) else {
            return history;
        };
        let saved_at = saved["saved_at"].as_f64().unwrap_or(0.0);
        if ((now - saved_at) / STEP).floor() >= LEN as f64 {
            return history;
        }
        for (key, series) in [
            ("battery", &mut history.battery),
            ("cpu", &mut history.cpu),
            ("cpu_temp", &mut history.cpu_temp),
        ] {
            if let Some(values) = saved["series"][key].as_array() {
                values
                    .iter()
                    .filter_map(Value::as_f64)
                    .for_each(|v| push(series, v));
            }
        }
        history
    }

    pub fn to_json(&self, now: f64) -> String {
        json!({
            "saved_at": now,
            "series": {"battery": self.battery, "cpu": self.cpu, "cpu_temp": self.cpu_temp},
        })
        .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_python_format() {
        let text = r#"{"saved_at": 1000.5, "series": {"battery": [50, 51], "cpu": [3.5], "cpu_temp": [41.0]}}"#;
        let history = History::from_json(text, 1100.0);
        assert_eq!(history.battery, [50.0, 51.0]);
        assert_eq!(history.cpu, [3.5]);
        assert_eq!(
            History::from_json(&history.to_json(1100.0), 1100.0).cpu_temp,
            [41.0]
        );
    }

    #[test]
    fn drops_stale_or_broken_files() {
        let text = r#"{"saved_at": 0, "series": {"battery": [50]}}"#;
        assert!(
            History::from_json(text, STEP * LEN as f64)
                .battery
                .is_empty()
        );
        assert!(History::from_json("{", 0.0).battery.is_empty());
    }

    #[test]
    fn keeps_the_last_window() {
        let mut series = VecDeque::new();
        (0..LEN + 5).for_each(|i| push(&mut series, i as f64));
        assert_eq!(series.len(), LEN);
        assert_eq!(series[0], 5.0);
    }
}
