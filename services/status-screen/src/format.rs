//! Human readable values.

use crate::text;

pub fn human_bytes(bytes: f64) -> String {
    let mut n = bytes;
    for unit in ["B", "KB", "MB", "GB"] {
        if n < 1024.0 {
            return match unit {
                "B" | "KB" => format!("{n:.0} {unit}"),
                _ => format!("{n:.1} {unit}"),
            };
        }
        n /= 1024.0;
    }
    format!("{n:.1} TB")
}

pub fn uptime(seconds: u64) -> String {
    let days = seconds / 86400;
    let hours = seconds % 86400 / 3600;
    let minutes = seconds % 3600 / 60;
    if days > 0 {
        format!("{days}{} {hours}h {minutes:02}m", text::DAYS)
    } else {
        format!("{hours}h {minutes:02}m")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes() {
        assert_eq!(human_bytes(0.0), "0 B");
        assert_eq!(human_bytes(1536.0), "2 KB");
        assert_eq!(human_bytes(1536.0 * 1024.0), "1.5 MB");
        assert_eq!(human_bytes(3.0 * 1024.0 * 1024.0 * 1024.0), "3.0 GB");
        assert_eq!(human_bytes(2048.0 * 1024f64.powi(4)), "2048.0 TB");
    }

    #[test]
    fn durations() {
        assert_eq!(uptime(59), "0h 00m");
        assert_eq!(uptime(3_900), "1h 05m");
        assert_eq!(uptime(90_300), "1d 1h 05m");
    }
}
