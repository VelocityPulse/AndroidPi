//! What the pages share: text, cards, header, footer, the sleep countdown and
//! the power menu.

use std::collections::VecDeque;

use crate::canvas::{Anchor, Canvas, Fonts, Rect, Style};
use crate::config::Config;
use crate::history;
use crate::pulse::{LAG, Pulse, SPAN, Series};
use crate::raster::{self, Reactor};
use crate::text;
use crate::theme::*;
use crate::ui::{Choice, PAGES, menu_boxes, power_icon_box};

/// Height of the strip left empty at the top: the rounded corners and the notch
/// of the panel hide what is drawn there.
pub(crate) const TOP: f32 = 56.0;
pub const STATUS_PAGE: usize = 0;
pub const PROCESSES_PAGE: usize = 1;
pub const PULSE_PAGE: usize = 2;
/// Space between a card edge and its content.
pub(crate) const PAD: f32 = 18.0;

/// What a frame redraws besides the gauges that move every time: the graphs and
/// the liquid take turns, they move slowly enough for half the frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Graphs,
    Liquid,
    All,
}

pub struct Painter {
    pub(crate) fonts: Fonts,
    /// Pixel map of the live page, built when first drawn.
    pub(crate) reactor: Option<Reactor>,
    /// Rings on the status page, known once it has been drawn.
    pub(crate) rings: usize,
    pub(crate) config: Config,
}

/// Green, amber or red as a resource fills up.
pub(crate) fn load_colour(part: f64) -> Rgb {
    if part < 0.6 {
        OK
    } else if part < 0.85 {
        WARN
    } else {
        BAD
    }
}

/// From cool blue through green and amber to red.
pub(crate) fn heat_colour(temperature: f64) -> Rgb {
    const STOPS: [(f64, Rgb); 4] = [(25.0, ACCENT), (38.0, OK), (55.0, WARN), (75.0, BAD)];
    let mut below = STOPS[0];
    for stop in STOPS {
        if temperature < stop.0 {
            let part = ((temperature - below.0) / (stop.0 - below.0).max(1.0)).clamp(0.0, 1.0);
            return raster::mix(below.1, stop.1, (part * 255.0) as u32);
        }
        below = stop;
    }
    below.1
}

pub(crate) fn fraction(used: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        used as f64 / total as f64
    }
}

/// One level from 0 to 1 per column for a saved history of percentages, newest
/// on the right.
pub(crate) fn history_levels(values: &VecDeque<f64>, columns: usize) -> Vec<Option<f64>> {
    let last = (history::LEN - 1) as f64;
    let first = last + 1.0 - values.len() as f64;
    (0..columns)
        .map(|column| {
            let at = column as f64 / (columns.max(2) - 1) as f64 * last - first;
            if at < 0.0 {
                return None;
            }
            let below = at.floor() as usize;
            let a = *values.get(below)?;
            let b = values.get(below + 1).copied().unwrap_or(a);
            Some((a + (b - a) * (at - below as f64)) / 100.0)
        })
        .collect()
}

/// Received bytes rising from the middle, sent ones hanging below, over the
/// last minutes.
pub(crate) fn traffic(c: &mut Canvas, rect: Rect, pulse: &Pulse) {
    let columns = (rect.x1 - rect.x0) as usize;
    let end = pulse.time_of_frame() - LAG;
    // Both directions share one scale, never below a few kilobytes.
    let scale = pulse
        .rx_series
        .max()
        .max(pulse.tx_series.max())
        .max(8.0 * 1024.0);
    let middle = ((rect.y0 + rect.y1) / 2.0).floor();
    let half = |c: &mut Canvas, series: &Series, colour, rect, hanging| {
        let levels: Vec<Option<f64>> = series
            .resample(end - SPAN, end, columns)
            .into_iter()
            // A square root keeps a trickle visible next to a download.
            .map(|v| v.map(|v| (v / scale).max(0.0).sqrt()))
            .collect();
        raster::area(c, rect, &levels, colour, CARD, hanging);
    };
    let top = Rect::new(rect.x0, rect.y0, rect.x1, middle);
    let bottom = Rect::new(rect.x0, middle, rect.x1, rect.y1);
    half(c, &pulse.rx_series, NET_DOWN, top, false);
    half(c, &pulse.tx_series, NET_UP, bottom, true);
}

impl Painter {
    pub fn new(fonts: Fonts, config: Config) -> Self {
        Self {
            fonts,
            reactor: None,
            rings: 3,
            config,
        }
    }

    /// Drop what only speeds the drawing up.
    pub fn release(&mut self) {
        self.reactor = None;
    }

    /// The moving parts of `page`, over that page drawn in full. Returns the
    /// boxes that were redrawn.
    pub fn frame(&mut self, c: &mut Canvas, page: usize, pulse: &Pulse, part: Part) -> Vec<Rect> {
        match page {
            STATUS_PAGE => self.status_frame(c, pulse, part),
            PROCESSES_PAGE => self.processes_frame(c, pulse),
            _ => self.pulse_frame(c, pulse, part),
        }
    }

    pub(crate) fn text(
        &mut self,
        c: &mut Canvas,
        x: f32,
        y: f32,
        text: &str,
        style: Style,
        colour: Rgb,
    ) {
        c.text(&mut self.fonts, x, y, text, style, colour, Anchor::LeftTop);
    }

    pub(crate) fn text_right(
        &mut self,
        c: &mut Canvas,
        x: f32,
        y: f32,
        text: &str,
        style: Style,
        colour: Rgb,
    ) {
        c.text(&mut self.fonts, x, y, text, style, colour, Anchor::RightTop);
    }

    pub(crate) fn text_center(
        &mut self,
        c: &mut Canvas,
        x: f32,
        y: f32,
        text: &str,
        style: Style,
        colour: Rgb,
    ) {
        c.text(&mut self.fonts, x, y, text, style, colour, Anchor::Center);
    }

    /// A card across the screen, from `y0` to `y1`.
    pub(crate) fn panel(&mut self, c: &mut Canvas, (y0, y1): (f32, f32)) {
        let right = c.width() as f32 - MARGIN;
        c.rounded_rect(Rect::new(MARGIN, y0, right, y1), RADIUS, CARD);
    }

    /// Page title with the clock and a line under it.
    pub(crate) fn header(&mut self, c: &mut Canvas, title: &str, clock: &str, under: &str) {
        let (left, right) = (MARGIN + 8.0, c.width() as f32 - MARGIN - 8.0);
        self.text(c, left, TOP + 30.0, title, Style::Big, FG);
        self.text_right(c, right, TOP + 36.0, clock, Style::Value, ACCENT);
        self.text_right(c, right, TOP + 76.0, under, Style::Small, DIM);
    }

    fn power_symbol(c: &mut Canvas, cx: f32, cy: f32, r: f32, colour: Rgb, width: f32) {
        c.arc(cx, cy, r, -60.0, 240.0, colour, width);
        c.polyline(&[(cx, cy - r - 2.0), (cx, cy)], colour, width);
    }

    pub(crate) fn footer(&mut self, c: &mut Canvas, message: &str, page: usize) {
        let (width, height) = (c.width() as f32, c.height() as f32);
        let icon = power_icon_box(width, height);
        c.ellipse(icon, CARD);
        Self::power_symbol(
            c,
            (icon.x0 + icon.x1) / 2.0,
            (icon.y0 + icon.y1) / 2.0,
            13.0,
            DIM,
            3.0,
        );
        let center = (width / 2.0).floor();
        self.text_center(c, center, height - 92.0, message, Style::Small, DIM);
        for i in 0..PAGES {
            let cx = center + (i as f32 - (PAGES - 1) as f32 / 2.0) * 26.0;
            let colour = if i == page { FG } else { TRACK };
            c.ellipse(
                Rect::new(cx - 6.0, height - 66.0, cx + 6.0, height - 54.0),
                colour,
            );
        }
        self.text_center(c, center, height - 30.0, text::HINT, Style::Small, DIM);
    }

    /// `frame` with the sleep timer: a thin bar at the top, and a banner during
    /// the dim phase.
    pub fn countdown(&mut self, c: &mut Canvas, frame: &Canvas, remaining: f64) {
        c.copy_from(frame);
        let (width, height) = (c.width() as f32, c.height() as f32);
        let part = (remaining / self.config.screen_timeout).clamp(0.0, 1.0) as f32;
        let dimming = remaining <= self.config.dim_before;
        let (left, span) = (MARGIN, width - 2.0 * MARGIN);
        let timer = |end: f32| Rect::new(left, TOP + 6.0, end, TOP + 12.0);
        c.rect(
            timer((left + span * part).floor()),
            if dimming { WARN } else { TRACK },
        );
        if dimming {
            let message = text::sleep_soon((remaining + 0.99).max(1.0) as u64);
            // Replaces the message line of the footer.
            let banner = Rect::new(MARGIN, height - 112.0, width - MARGIN, height - 74.0);
            c.rounded_rect(banner, 18.0, BANNER);
            let middle = ((banner.y0 + banner.y1) / 2.0).floor();
            self.text_center(
                c,
                (width / 2.0).floor(),
                middle,
                &message,
                Style::Small,
                WARN,
            );
        }
    }

    pub fn power_menu(&mut self, c: &mut Canvas, background: &Canvas, selected: usize) {
        c.copy_from(background);
        c.fade(BG, 0.88);
        let (width, height) = (c.width() as f32, c.height() as f32);
        let (cx, middle) = ((width / 2.0).floor(), (height / 2.0).floor());
        Self::power_symbol(c, cx, middle - 330.0, 34.0, FG, 6.0);
        self.text_center(c, cx, middle - 250.0, text::POWER_MENU, Style::Big, FG);
        let boxes = menu_boxes(width, height);
        for (i, (choice, rect)) in Choice::ALL.into_iter().zip(boxes).enumerate() {
            let (label, colour) = match choice {
                Choice::Poweroff => (text::POWEROFF, BAD),
                Choice::Reboot => (text::REBOOT, WARN),
                Choice::Cancel => (text::CANCEL, DIM),
            };
            let active = i == selected;
            c.rounded_rect(rect, 30.0, colour);
            if !active {
                let inner = Rect::new(rect.x0 + 4.0, rect.y0 + 4.0, rect.x1 - 4.0, rect.y1 - 4.0);
                c.rounded_rect(inner, 26.0, CARD);
            }
            let ink = if active { BG } else { colour };
            let center = ((rect.y0 + rect.y1) / 2.0).floor();
            self.text_center(c, cx, center, label, Style::Big, ink);
        }
        self.text_center(
            c,
            cx,
            boxes[2].y1 + 60.0,
            text::POWER_MENU_HELP,
            Style::Small,
            DIM,
        );
    }

    /// Full screen notice shown while powering off or rebooting.
    pub fn message(&mut self, c: &mut Canvas, title: &str, subtitle: &str) {
        c.clear(BG);
        let cx = (c.width() / 2) as f32;
        let middle = (c.height() / 2) as f32;
        Self::power_symbol(c, cx, middle - 120.0, 40.0, ACCENT, 6.0);
        self.text_center(c, cx, middle, title, Style::Big, FG);
        self.text_center(c, cx, middle + 70.0, subtitle, Style::Text, DIM);
    }

    /// Cut `command` to `max` pixels, marking the cut with an ellipsis.
    pub(crate) fn fit(&self, command: &str, style: Style, max: f32) -> String {
        if self.fonts.width(style, command) <= max {
            return command.to_string();
        }
        let ellipsis = self.fonts.width(style, "…");
        let mut kept = String::new();
        for c in command.chars() {
            kept.push(c);
            if self.fonts.width(style, &kept) + ellipsis > max {
                kept.pop();
                break;
            }
        }
        kept.push('…');
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_fills_from_the_right() {
        let values: VecDeque<f64> = (0..history::LEN / 2).map(|_| 50.0).collect();
        let levels = history_levels(&values, 100);
        assert_eq!(levels[10], None);
        assert_eq!(levels[99], Some(0.5));
        assert_eq!(levels[60], Some(0.5));
    }
}
