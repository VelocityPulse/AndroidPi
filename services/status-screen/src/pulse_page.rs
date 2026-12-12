//! Layout of the live page.

use std::f32::consts::TAU;

use crate::canvas::{Anchor, Canvas, Rect, Style};
use crate::data::ChargeState;
use crate::format::human_bytes;
use crate::history::History;
use crate::painter::{PULSE_PAGE, Painter, TOP};
use crate::pulse::{LAG, Pulse, SPAN, Slow};
use crate::raster::{self, Reactor, Sector};
use crate::text;
use crate::theme::*;

const CENTER_Y: f32 = TOP + 444.0;
/// Radius of the circle of core numbers.
const NUMBERS: f32 = 316.0;
const PAD: f32 = 18.0;

const CPU_CARD: (f32, f32) = (TOP + 790.0, TOP + 974.0);
const NET_CARD: (f32, f32) = (TOP + 986.0, TOP + 1140.0);
const TILES: (f32, f32) = (TOP + 1152.0, TOP + 1292.0);
const HEAT_CARD: (f32, f32) = (TOP + 1304.0, TOP + 1382.0);

/// What a frame redraws besides the reactor: the graphs and the battery take
/// turns, they move slowly enough for fifteen frames a second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Graphs,
    Battery,
    All,
}

fn graph_boxes(width: f32) -> [Rect; 2] {
    let (x0, x1) = (MARGIN + PAD, width - MARGIN - PAD);
    [
        Rect::new(x0, CPU_CARD.0 + PAD + 36.0, x1, CPU_CARD.1 - PAD),
        Rect::new(x0, NET_CARD.0 + PAD + 34.0, x1, NET_CARD.1 - PAD + 4.0),
    ]
}

fn battery_box(width: f32) -> Rect {
    Rect::new(MARGIN, TILES.0, (width / 2.0).floor() - 6.0, TILES.1)
}

/// What the live page needs besides the animated state.
pub struct PulseInfo<'a> {
    pub history: &'a History,
    /// Cost of one animated frame, seconds; 0 when not measured yet.
    pub frame_cost: f64,
    pub frames_per_second: f64,
}

fn count(value: f64) -> String {
    if value < 1000.0 {
        format!("{value:.0}")
    } else {
        format!("{:.1}k", value / 1000.0)
    }
}

fn rate(value: f64) -> String {
    format!("{}/s", human_bytes(value))
}

fn heat_colour(temperature: f64) -> Rgb {
    // From cool blue through green and amber to red.
    const STOPS: [(f64, Rgb); 4] = [(25.0, ACCENT), (38.0, OK), (55.0, WARN), (75.0, BAD)];
    let mut below = STOPS[0];
    for stop in STOPS {
        if temperature < stop.0 {
            let part = ((temperature - below.0) / (stop.0 - below.0).max(1.0)).clamp(0.0, 1.0);
            let channel =
                |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * part) as u8;
            return Rgb(
                channel(below.1.0, stop.1.0),
                channel(below.1.1, stop.1.1),
                channel(below.1.2, stop.1.2),
            );
        }
        below = stop;
    }
    below.1
}

impl Painter {
    /// The whole live page.
    pub fn pulse(&mut self, c: &mut Canvas, pulse: &Pulse, info: &PulseInfo) {
        c.clear(BG);
        let width = c.width() as f32;
        let (left, right) = (MARGIN + 8.0, width - MARGIN - 8.0);
        self.text(c, left, TOP + 30.0, text::PULSE, Style::Big, FG);
        if let Some(slow) = &pulse.slow {
            self.text_right(c, right, TOP + 36.0, &slow.clock, Style::Value, ACCENT);
            let up = text::up(&slow.uptime);
            self.text_right(c, right, TOP + 76.0, &up, Style::Small, DIM);
        }

        self.core_numbers(c, pulse);
        if let Some(slow) = &pulse.slow {
            self.corners(c, pulse, slow);
        }

        let mut y = CPU_CARD.0;
        self.panel(c, CPU_CARD, MARGIN, width - MARGIN);
        self.text(c, left + 10.0, y + PAD, text::CPU_GRAPH, Style::Small, DIM);
        let peak = text::peak(&format!("{:.0}%", 100.0 * pulse.cpu_series.max()));
        self.text_right(c, right - 10.0, y + PAD, &peak, Style::Small, ACCENT);

        y = NET_CARD.0;
        self.panel(c, NET_CARD, MARGIN, width - MARGIN);
        self.text(c, left + 10.0, y + PAD, text::NET_GRAPH, Style::Small, DIM);
        let latest = |series: &crate::pulse::Series, now: f64| series.mean_since(now - 2.0);
        let now = pulse.time_of_frame();
        let down = format!("↓ {}", rate(latest(&pulse.rx_series, now)));
        let up = format!("↑ {}", rate(latest(&pulse.tx_series, now)));
        self.text_right(c, right - 10.0, y + PAD, &up, Style::Small, NET_UP);
        let at = right - 10.0 - self.fonts.width(Style::Small, &up) - 24.0;
        self.text_right(c, at, y + PAD, &down, Style::Small, NET_DOWN);

        self.temperature_tile(c, pulse);
        self.heat_strip(c, info.history);

        let message = if info.frame_cost > 0.0 {
            text::frame_cost(info.frames_per_second, info.frame_cost * 1000.0)
        } else {
            String::new()
        };
        self.footer(c, &message, PULSE_PAGE);
        self.pulse_frame(c, pulse, Part::All);
    }

    /// The animated parts alone, over a page drawn by `pulse`. Returns the boxes
    /// that were redrawn.
    pub fn pulse_frame(&mut self, c: &mut Canvas, pulse: &Pulse, part: Part) -> Vec<Rect> {
        let width = c.width() as f32;
        let cx = (width / 2.0).floor();
        let cores = pulse.cores.len().max(1);
        if self.reactor.as_ref().is_none_or(|r| r.cores() != cores) {
            self.reactor = Some(Reactor::new(c.width(), c.height(), cx, CENTER_Y, cores));
        }
        let sectors: Vec<Sector> = pulse
            .cores
            .iter()
            .map(|core| Sector {
                usage: core.usage.shown,
                peak: core.usage.peak,
                speed: core.speed.shown,
                big: core.big,
            })
            .collect();
        if let Some(reactor) = &self.reactor {
            reactor.draw(c, &sectors, pulse.sweep);
        }
        let percent = format!("{:.0}%", 100.0 * pulse.cpu.shown);
        self.text_center(c, cx, CENTER_Y - 10.0, &percent, Style::Clock, FG);
        self.text_center(c, cx, CENTER_Y - 76.0, text::LOAD, Style::Small, DIM);
        let hottest = pulse.slow.as_ref().and_then(|s| {
            s.temps
                .iter()
                .find(|(label, _)| *label == text::BIG_CORES)
                .and_then(|&(_, t)| t)
        });
        if let Some(t) = hottest {
            let label = format!("{t:.0} °C");
            self.text_center(c, cx, CENTER_Y + 68.0, &label, Style::Value, heat_colour(t));
        }

        let mut drawn = Reactor::bounds(cx, CENTER_Y).to_vec();
        if part != Part::Battery {
            self.graphs(c, pulse);
            drawn.extend(graph_boxes(width));
        }
        if part != Part::Graphs {
            self.battery_tile(c, pulse);
            drawn.push(battery_box(width));
        }
        drawn
    }

    /// Drop what only speeds the drawing up.
    pub fn release(&mut self) {
        self.reactor = None;
    }

    fn panel(&mut self, c: &mut Canvas, (y0, y1): (f32, f32), x0: f32, x1: f32) {
        c.rounded_rect(Rect::new(x0, y0, x1, y1), RADIUS, CARD);
    }

    fn core_numbers(&mut self, c: &mut Canvas, pulse: &Pulse) {
        let cx = (c.width() / 2) as f32;
        let sector = TAU / pulse.cores.len().max(1) as f32;
        for (i, core) in pulse.cores.iter().enumerate() {
            let angle = (i as f32 + 0.5) * sector;
            let (x, y) = (cx + NUMBERS * angle.sin(), CENTER_Y - NUMBERS * angle.cos());
            let colour = if core.big { BIG_HIGH } else { LITTLE_HIGH };
            let number = core.number.to_string();
            self.text_center(c, x, y, &number, Style::MonoBold, colour);
        }
    }

    /// Small figures in the corners left free by the reactor.
    fn corners(&mut self, c: &mut Canvas, pulse: &Pulse, slow: &Slow) {
        let (left, right) = (MARGIN + 8.0, c.width() as f32 - MARGIN - 8.0);
        let (top, bottom) = (CENTER_Y - 318.0, CENTER_Y + 252.0);
        let big = pulse.cores.iter().filter(|core| core.big).count();
        let little = pulse.cores.len() - big;

        self.text(c, left, top, text::INTERRUPTS, Style::Small, DIM);
        let value = count(slow.interrupts);
        self.text(c, left, top + 26.0, &value, Style::Value, FG);

        self.text_right(c, right, top, text::SWITCHES, Style::Small, DIM);
        let value = count(slow.switches);
        self.text_right(c, right, top + 26.0, &value, Style::Value, FG);

        self.text(c, left, bottom, text::FLASH, Style::Small, DIM);
        let read = format!("↓ {}", human_bytes(slow.read));
        let written = format!("↑ {}", human_bytes(slow.written));
        self.text(c, left, bottom + 26.0, &read, Style::Small, FG);
        self.text(c, left, bottom + 52.0, &written, Style::Small, FG);

        self.text_right(c, right, bottom, text::RUNNING, Style::Small, DIM);
        let value = format!("{} / {}", slow.running, slow.tasks);
        self.text_right(c, right, bottom + 26.0, &value, Style::Value, FG);
        if big > 0 {
            let fast = text::fast_cores(big);
            self.text_right(c, right, bottom + 62.0, &fast, Style::Small, BIG_HIGH);
            let at = right - self.fonts.width(Style::Small, &fast) - 14.0;
            let slow = text::slow_cores(little);
            self.text_right(c, at, bottom + 62.0, &slow, Style::Small, LITTLE_HIGH);
        }
    }

    fn graphs(&mut self, c: &mut Canvas, pulse: &Pulse) {
        let (x0, x1) = (MARGIN + PAD, c.width() as f32 - MARGIN - PAD);
        let columns = (x1 - x0) as usize;
        let end = pulse.time_of_frame() - LAG;
        let start = end - SPAN;

        let levels = pulse.cpu_series.resample(start, end, columns);
        let (top, bottom) = (CPU_CARD.0 + PAD + 36.0, CPU_CARD.1 - PAD);
        raster::area(
            c,
            Rect::new(x0, top, x1, bottom),
            &levels,
            ACCENT,
            CARD,
            false,
        );

        // Both directions share one scale, never below a few kilobytes.
        let scale = pulse
            .rx_series
            .max()
            .max(pulse.tx_series.max())
            .max(8.0 * 1024.0);
        let (top, bottom) = (NET_CARD.0 + PAD + 34.0, NET_CARD.1 - PAD + 4.0);
        let middle = ((top + bottom) / 2.0).floor();
        for (series, colour, rect, hanging) in [
            (
                &pulse.rx_series,
                NET_DOWN,
                Rect::new(x0, top, x1, middle),
                false,
            ),
            (
                &pulse.tx_series,
                NET_UP,
                Rect::new(x0, middle, x1, bottom),
                true,
            ),
        ] {
            let levels: Vec<Option<f64>> = series
                .resample(start, end, columns)
                .into_iter()
                // A square root keeps a trickle visible next to a download.
                .map(|v| v.map(|v| (v / scale).max(0.0).sqrt()))
                .collect();
            raster::area(c, rect, &levels, colour, CARD, hanging);
        }
    }

    fn battery_tile(&mut self, c: &mut Canvas, pulse: &Pulse) {
        let width = c.width() as f32;
        let rect = battery_box(width);
        let Some(slow) = &pulse.slow else {
            c.rounded_rect(rect, RADIUS, CARD);
            return;
        };
        let b = &slow.battery;
        let colour = match b.state {
            ChargeState::Paused => ACCENT,
            ChargeState::Charging | ChargeState::Full => OK,
            ChargeState::Discharging => WARN,
        };
        let level = b.capacity as f64 / 100.0;
        raster::liquid(c, rect, RADIUS, level, colour, pulse.time);
        let (x, y) = (rect.x0 + PAD + 4.0, rect.y0 + PAD);
        self.text(c, x, y, text::BATTERY_TILE, Style::Small, FG);
        self.text(c, x, y + 28.0, &format!("{}%", b.capacity), Style::Big, FG);
        let watts = b.voltage * b.current.unsigned_abs() as f64 / 1000.0;
        let flow = if b.current < 0 {
            text::from_battery(watts)
        } else {
            text::into_battery(watts)
        };
        let right = rect.x1 - PAD;
        let current = format!("{:+} mA", b.current);
        self.text_right(c, right, y, &current, Style::Small, FG);
        c.text(
            &mut self.fonts,
            right,
            y + 82.0,
            &flow,
            Style::Small,
            FG,
            Anchor::RightTop,
        );
    }

    fn temperature_tile(&mut self, c: &mut Canvas, pulse: &Pulse) {
        let width = c.width() as f32;
        let rect = Rect::new(
            (width / 2.0).floor() + 6.0,
            TILES.0,
            width - MARGIN,
            TILES.1,
        );
        c.rounded_rect(rect, RADIUS, CARD);
        let Some(slow) = &pulse.slow else {
            return;
        };
        let (x0, x1) = (rect.x0 + PAD, rect.x1 - PAD);
        let mut y = rect.y0 + 14.0;
        for &(label, temperature) in &slow.temps {
            let Some(t) = temperature else { continue };
            if y + 28.0 > rect.y1 {
                break;
            }
            self.text(c, x0, y, label, Style::Small, DIM);
            let value = format!("{t:.0}°");
            self.text_right(c, x1, y, &value, Style::Small, heat_colour(t));
            // From 20 to 80 degrees.
            let part = ((t - 20.0) / 60.0).clamp(0.04, 1.0) as f32;
            let (from, to) = (x0 + 134.0, x1 - 50.0);
            c.rounded_rect(Rect::new(from, y + 8.0, to, y + 18.0), 5.0, TRACK_LOW);
            let end = from + (to - from) * part;
            c.rounded_rect(Rect::new(from, y + 8.0, end, y + 18.0), 5.0, heat_colour(t));
            y += 29.0;
        }
    }

    /// Temperature of the processor, one thin column per sample.
    fn heat_strip(&mut self, c: &mut Canvas, history: &History) {
        let width = c.width() as f32;
        let (x0, x1) = (MARGIN + PAD, width - MARGIN - PAD);
        let y = HEAT_CARD.0;
        self.panel(c, HEAT_CARD, MARGIN, width - MARGIN);
        self.text(c, x0, y + 12.0, text::HEAT_STRIP, Style::Small, DIM);
        let values = &history.cpu_temp;
        let (min, max) = values
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        if !values.is_empty() {
            let range = format!("{min:.0}–{max:.0} °C");
            self.text_right(c, x1, y + 12.0, &range, Style::Small, DIM);
        }
        let (top, bottom) = (y + 46.0, y + 64.0);
        c.rect(Rect::new(x0, top, x1, bottom), TRACK_LOW);
        let step = (x1 - x0) / crate::history::LEN as f32;
        let start = x1 - step * values.len() as f32;
        for (i, &t) in values.iter().enumerate() {
            let from = (start + i as f32 * step).floor();
            let to = (start + (i + 1) as f32 * step).floor();
            c.rect(Rect::new(from, top, to, bottom), heat_colour(t));
        }
    }
}
