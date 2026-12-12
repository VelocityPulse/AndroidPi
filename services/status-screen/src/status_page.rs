//! Layout of the home page.

use crate::canvas::{Canvas, Rect, Style};
use crate::data::{ChargeState, Status};
use crate::format::human_bytes;
use crate::history::History;
use crate::painter::{
    PAD, Painter, Part, STATUS_PAGE, TOP, fraction, heat_colour, history_levels, load_colour,
    traffic,
};
use crate::pulse::Pulse;
use crate::raster;
use crate::text;
use crate::theme::*;

const CLOCK_Y: f32 = TOP + 108.0;
const SECONDS: (f32, f32) = (TOP + 208.0, TOP + 216.0);
const RINGS_CARD: (f32, f32) = (TOP + 230.0, TOP + 462.0);
const RING_Y: f32 = RINGS_CARD.0 + 90.0;
const RING: (f32, f32) = (66.0, 14.0);
const BATTERY_CARD: (f32, f32) = (TOP + 478.0, TOP + 726.0);
const NET_CARD: (f32, f32) = (TOP + 742.0, TOP + 962.0);
const HISTORY_CARD: (f32, f32) = (TOP + 978.0, TOP + 1152.0);
const TEMPS_CARD: (f32, f32) = (TOP + 1164.0, TOP + 1258.0);
const SERVICES_CARD: (f32, f32) = (TOP + 1270.0, TOP + 1368.0);

/// Centre of ring `i` of `count`, across the card.
fn ring_x(width: f32, i: usize, count: usize) -> f32 {
    let inner = width - 2.0 * MARGIN;
    MARGIN + inner * (i as f32 + 0.5) / count as f32
}

fn tank() -> Rect {
    let top = BATTERY_CARD.0 + PAD;
    Rect::new(
        MARGIN + PAD,
        top,
        MARGIN + PAD + 180.0,
        BATTERY_CARD.1 - PAD,
    )
}

fn traffic_box(width: f32) -> Rect {
    Rect::new(
        MARGIN + PAD,
        NET_CARD.0 + 108.0,
        width - MARGIN - PAD,
        NET_CARD.1 - 12.0,
    )
}

fn state_colour(state: ChargeState) -> Rgb {
    match state {
        ChargeState::Paused => ACCENT,
        ChargeState::Charging | ChargeState::Full => OK,
        ChargeState::Discharging => WARN,
    }
}

impl Painter {
    /// The whole home page.
    pub fn status(&mut self, c: &mut Canvas, s: &Status, history: &History, pulse: &Pulse) {
        c.clear(BG);
        let width = c.width() as f32;
        let (cx, left, right) = ((width / 2.0).floor(), MARGIN + 8.0, width - MARGIN - 8.0);

        // Header: who, since when, and a large clock.
        self.text(c, left, TOP + 16.0, &s.host, Style::Value, ACCENT);
        let up = text::up(&s.uptime);
        self.text_right(c, right, TOP + 20.0, &up, Style::Small, DIM);
        self.text_center(c, cx, CLOCK_Y, &s.time, Style::Huge, FG);
        self.text_center(c, cx, TOP + 186.0, &s.date, Style::Value, DIM);

        self.rings_card(c, s);
        self.battery_card(c, s, history);
        self.network_card(c, s);
        self.history_card(c, history);
        self.temperature_card(c, s);
        self.services_card(c, s);

        self.footer(c, "", STATUS_PAGE);
        self.status_frame(c, pulse, Part::All);
    }

    /// Processor, memory and disks as rings.
    fn rings_card(&mut self, c: &mut Canvas, s: &Status) {
        let width = c.width() as f32;
        self.panel(c, RINGS_CARD);
        let system = &s.system;
        let count = 2 + system.disks.len().min(2);
        self.rings = count;
        let memory = fraction(system.mem_used, system.mem_total);
        let mut gauges = vec![
            (text::PROCESSOR.to_string(), text::cores(system.cpus), None),
            (
                text::MEMORY.to_string(),
                text::free(&human_bytes((system.mem_total - system.mem_used) as f64)),
                Some(memory),
            ),
        ];
        gauges.extend(system.disks.iter().take(2).map(|disk| {
            (
                text::disk(&disk.mount),
                text::free(&human_bytes(disk.free as f64)),
                Some(fraction(disk.used, disk.total)),
            )
        }));
        for (i, (label, detail, value)) in gauges.into_iter().enumerate() {
            let x = ring_x(width, i, count).floor();
            // The processor ring is animated, `status_frame` draws it.
            if let Some(value) = value {
                let colour = load_colour(value);
                let centre = (x, RING_Y);
                raster::ring(c, centre, RING.0, RING.1, value, ACCENT, colour, CARD);
                let percent = format!("{:.0}%", 100.0 * value);
                self.text_center(c, x, RING_Y, &percent, Style::Medium, FG);
            }
            self.text_center(c, x, RINGS_CARD.0 + 184.0, &label, Style::Text, FG);
            self.text_center(c, x, RINGS_CARD.0 + 214.0, &detail, Style::Small, DIM);
        }
    }

    /// The tank on the left is animated; figures and the 6 h curve on the right.
    fn battery_card(&mut self, c: &mut Canvas, s: &Status, history: &History) {
        let width = c.width() as f32;
        self.panel(c, BATTERY_CARD);
        let b = &s.battery;
        let (state, colour) = (
            match b.state {
                ChargeState::Paused => text::PAUSED,
                ChargeState::Charging => text::CHARGING,
                ChargeState::Full => text::FULL,
                ChargeState::Discharging => text::DISCHARGING,
            },
            state_colour(b.state),
        );
        let (x0, x1) = (tank().x1 + 24.0, width - MARGIN - PAD);
        let y = BATTERY_CARD.0 + PAD;
        self.text(c, x0, y, text::BATTERY_TITLE, Style::Small, DIM);
        self.text_right(c, x1, y, state, Style::Small, colour);
        let watts = b.voltage * b.current.unsigned_abs() as f64 / 1000.0;
        let figures = format!("{:.2} V · {:+} mA · {watts:.2} W", b.voltage, b.current);
        self.text(c, x0, y + 34.0, &figures, Style::Small, FG);
        let (low, high) = (self.config.charge_low, self.config.charge_high);
        let kept = format!("{:.1} °C · {}", b.temp, text::charge_range(low, high));
        self.text(c, x0, y + 64.0, &kept, Style::Small, DIM);

        let chart = Rect::new(x0, y + 100.0, x1, y + 180.0);
        let levels = history_levels(&history.battery, (x1 - x0) as usize);
        raster::area(c, chart, &levels, colour, CARD, false);
        for limit in [low, high] {
            let level = chart.y1 - 1.5 - (limit as f32 / 100.0) * (chart.y1 - chart.y0 - 5.0);
            c.rect(Rect::new(x0, level.floor(), x1, level.floor() + 1.0), BAND);
        }
        self.text(c, x0, y + 188.0, text::HISTORY, Style::Small, DIM);
    }

    /// Name and address; rates and curves are animated.
    fn network_card(&mut self, c: &mut Canvas, s: &Status) {
        let width = c.width() as f32;
        self.panel(c, NET_CARD);
        let n = &s.network;
        let (x0, x1) = (MARGIN + PAD, width - MARGIN - PAD);
        let y = NET_CARD.0 + PAD;
        self.text(c, x0, y, text::NETWORK, Style::Small, DIM);
        if n.ssid.is_empty() || n.ip.is_empty() {
            self.text(c, x0, y + 32.0, text::NO_WIFI, Style::Value, BAD);
            return;
        }
        // Four bars of signal.
        for i in 0..4 {
            let height = 8.0 + i as f32 * 7.0;
            let x = x1 - 44.0 + i as f32 * 12.0;
            let on = n.signal > f64::from(i) / 4.0 + 0.01;
            let colour = if on { OK } else { TRACK };
            let base = y + 56.0;
            c.rounded_rect(Rect::new(x, base - height, x + 8.0, base), 2.0, colour);
        }
        let ssid = self.fit(&n.ssid, Style::Value, 300.0);
        self.text(c, x0, y + 32.0, &ssid, Style::Value, FG);
        self.text_right(c, x1 - 62.0, y + 32.0, &n.ip, Style::Value, ACCENT);
    }

    fn history_card(&mut self, c: &mut Canvas, history: &History) {
        let width = c.width() as f32;
        self.panel(c, HISTORY_CARD);
        let (x0, x1) = (MARGIN + PAD, width - MARGIN - PAD);
        let y = HISTORY_CARD.0 + PAD;
        self.text(c, x0, y, text::LOAD_AND_HEAT, Style::Small, DIM);
        let temps = &history.cpu_temp;
        if !temps.is_empty() {
            let (min, max) = temps
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
            let range = format!("{min:.0}–{max:.0} °C");
            self.text_right(c, x1, y, &range, Style::Small, DIM);
        }
        let chart = Rect::new(x0, y + 30.0, x1, y + 104.0);
        let levels = history_levels(&history.cpu, (x1 - x0) as usize);
        raster::area(c, chart, &levels, ACCENT, CARD, false);

        // Temperature of the processor, one thin column per sample.
        let (top, bottom) = (y + 114.0, y + 132.0);
        c.rect(Rect::new(x0, top, x1, bottom), TRACK_LOW);
        let step = (x1 - x0) / crate::history::LEN as f32;
        let start = x1 - step * temps.len() as f32;
        for (i, &t) in temps.iter().enumerate() {
            let from = (start + i as f32 * step).floor();
            let to = (start + (i + 1) as f32 * step).floor();
            c.rect(Rect::new(from, top, to, bottom), heat_colour(t));
        }
    }

    fn temperature_card(&mut self, c: &mut Canvas, s: &Status) {
        let width = c.width() as f32;
        self.panel(c, TEMPS_CARD);
        let temps: Vec<(&str, f64)> = s
            .system
            .temps
            .iter()
            .filter_map(|&(label, t)| Some((label, t?)))
            .collect();
        let count = temps.len().max(1);
        for (i, (label, t)) in temps.into_iter().enumerate() {
            let x = ring_x(width, i, count).floor();
            let y = TEMPS_CARD.0;
            let value = format!("{t:.0}°");
            self.text_center(c, x, y + 34.0, &value, Style::Medium, heat_colour(t));
            self.text_center(c, x, y + 72.0, label, Style::Small, DIM);
        }
    }

    /// One pill per service, with a glowing dot.
    fn services_card(&mut self, c: &mut Canvas, s: &Status) {
        self.panel(c, SERVICES_CARD);
        let (mut x, y) = (MARGIN + PAD, SERVICES_CARD.0 + PAD);
        self.text(c, x, y - 4.0, text::SERVICES, Style::Small, DIM);
        for (name, up) in &s.services {
            let (dot, ink) = if *up { (OK, FG) } else { (BAD, BAD) };
            let wide = 50.0 + self.fonts.width(Style::Small, name);
            let pill = Rect::new(x, y + 28.0, x + wide, y + 64.0);
            c.rounded_rect(pill, 18.0, TRACK_LOW);
            let halo = raster::mix(TRACK_LOW, dot, 70);
            c.ellipse(Rect::new(x + 10.0, y + 37.0, x + 28.0, y + 55.0), halo);
            c.ellipse(Rect::new(x + 13.0, y + 40.0, x + 25.0, y + 52.0), dot);
            self.text(c, x + 36.0, y + 34.0, name, Style::Small, ink);
            x += wide + 12.0;
        }
    }

    /// The animated parts alone: seconds, processor ring, and in turn the
    /// traffic or the battery tank.
    pub(crate) fn status_frame(&mut self, c: &mut Canvas, pulse: &Pulse, part: Part) -> Vec<Rect> {
        let width = c.width() as f32;
        let mut drawn = Vec::new();

        // A minute filling up under the date.
        let (x0, x1) = (width / 2.0 - 180.0, width / 2.0 + 180.0);
        let line = Rect::new(x0 - 12.0, SECONDS.0 - 8.0, x1 + 12.0, SECONDS.1 + 8.0);
        c.rect(line, BG);
        c.rounded_rect(Rect::new(x0, SECONDS.0, x1, SECONDS.1), 4.0, TRACK_LOW);
        let end = x0 + (x1 - x0) * (pulse.second() / 60.0) as f32;
        let middle = (SECONDS.0 + SECONDS.1) / 2.0;
        c.rounded_rect(
            Rect::new(x0, SECONDS.0, end.max(x0 + 8.0), SECONDS.1),
            4.0,
            ACCENT,
        );
        let halo = raster::mix(BG, ACCENT, 90);
        c.ellipse(
            Rect::new(end - 10.0, middle - 10.0, end + 10.0, middle + 10.0),
            halo,
        );
        c.ellipse(
            Rect::new(end - 5.0, middle - 5.0, end + 5.0, middle + 5.0),
            FG,
        );
        drawn.push(line);

        // Processor ring.
        let x = ring_x(width, 0, self.rings).floor();
        let value = pulse.cpu.shown;
        let colour = load_colour(value);
        let centre = (x, RING_Y);
        raster::ring(c, centre, RING.0, RING.1, value, ACCENT, colour, CARD);
        let percent = format!("{:.0}%", 100.0 * value);
        self.text_center(c, x, RING_Y, &percent, Style::Medium, FG);
        let reach = RING.0 + 7.0;
        drawn.push(Rect::new(
            x - reach,
            RING_Y - reach,
            x + reach,
            RING_Y + reach,
        ));

        if part != Part::Liquid {
            // Rates of the last seconds, then five minutes of curves.
            let (x0, x1) = (MARGIN + PAD, width - MARGIN - PAD);
            let y = NET_CARD.0 + PAD + 66.0;
            let rates = Rect::new(x0, y, x1, y + 24.0);
            c.rect(rates, CARD);
            let recent = pulse.time_of_frame() - 2.5;
            let down = pulse.rx_series.mean_since(recent);
            let up = pulse.tx_series.mean_since(recent);
            let down = format!("↓ {}/s", human_bytes(down));
            let up = format!("↑ {}/s", human_bytes(up));
            self.text(c, x0, y, &down, Style::Small, NET_DOWN);
            self.text(c, x0 + 170.0, y, &up, Style::Small, NET_UP);
            self.text_right(c, x1, y, text::LAST_MINUTES, Style::Small, DIM);
            traffic(c, traffic_box(width), pulse);
            drawn.push(rates);
            drawn.push(traffic_box(width));
        }
        if part != Part::Graphs {
            let tank = tank();
            if let Some(slow) = &pulse.slow {
                let b = &slow.battery;
                let level = b.capacity as f64 / 100.0;
                let colour = state_colour(b.state);
                let around = (CARD, TRACK_LOW);
                raster::liquid(c, tank, 18.0, level, colour, pulse.time, around);
                // The limits the charge is kept between.
                for limit in [self.config.charge_low, self.config.charge_high] {
                    let y = (tank.y1 - (tank.y1 - tank.y0) * limit as f32 / 100.0).floor();
                    for i in 0..9 {
                        let x = tank.x0 + 6.0 + i as f32 * 20.0;
                        c.rect(Rect::new(x, y, x + 9.0, y + 2.0), FG);
                    }
                }
                let middle = (tank.x0 + tank.x1) / 2.0;
                let percent = format!("{}%", b.capacity);
                self.text_center(c, middle, tank.y0 + 52.0, &percent, Style::Big, FG);
            } else {
                c.rounded_rect(tank, 18.0, TRACK_LOW);
            }
            drawn.push(tank);
        }
        drawn
    }
}
