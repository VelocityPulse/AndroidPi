//! Settings read from the environment (exported by the OpenRC script).

use std::str::FromStr;

#[derive(Clone, Debug)]
pub struct Config {
    /// Seconds without input before the panel goes to sleep.
    pub screen_timeout: f64,
    /// Before going to sleep the panel dims for this many seconds and shows a
    /// countdown; any touch or key press restores it and restarts the timer.
    pub dim_before: f64,
    pub brightness: String,
    pub dim_brightness: String,
    pub charge_low: i64,
    pub charge_high: i64,
    pub services: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            screen_timeout: 30.0,
            dim_before: 10.0,
            brightness: "120".into(),
            dim_brightness: "25".into(),
            charge_low: 45,
            charge_high: 55,
            services: ["sshd", "networkmanager", "charge-limit"]
                .map(String::from)
                .to_vec(),
        }
    }
}

impl Config {
    pub fn from_env() -> Self {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// An unset or unparsable variable keeps its default value.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        fn number<T: FromStr>(value: Option<String>, default: T) -> T {
            value.and_then(|v| v.trim().parse().ok()).unwrap_or(default)
        }
        let default = Self::default();
        Self {
            screen_timeout: number(lookup("SCREEN_TIMEOUT"), default.screen_timeout),
            dim_before: number(lookup("SCREEN_DIM_BEFORE"), default.dim_before),
            brightness: lookup("SCREEN_BRIGHTNESS").unwrap_or(default.brightness),
            dim_brightness: lookup("SCREEN_DIM_BRIGHTNESS").unwrap_or(default.dim_brightness),
            charge_low: number(lookup("CHARGE_LIMIT_LOW"), default.charge_low),
            charge_high: number(lookup("CHARGE_LIMIT_HIGH"), default.charge_high),
            services: lookup("SCREEN_SERVICES")
                .map(|v| v.split_whitespace().map(String::from).collect())
                .unwrap_or(default.services),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_overrides_defaults() {
        let config = Config::from_lookup(|name| match name {
            "SCREEN_TIMEOUT" => Some("60".into()),
            "SCREEN_SERVICES" => Some("sshd  caddy".into()),
            "CHARGE_LIMIT_HIGH" => Some("oops".into()),
            _ => None,
        });
        assert_eq!(config.screen_timeout, 60.0);
        assert_eq!(config.services, ["sshd", "caddy"]);
        assert_eq!(config.charge_high, 55);
    }
}
