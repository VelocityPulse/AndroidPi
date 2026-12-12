//! Layout of the pages, the power menu and the sleep countdown.

use std::collections::VecDeque;

use crate::canvas::{Anchor, Canvas, Fonts, Rect, Style};
use crate::config::Config;
use crate::data::{ChargeState, Core, ProcessTable, Status};
use crate::format::human_bytes;
use crate::history::{self, History};
use crate::raster::Reactor;
use crate::text;
use crate::theme::*;
use crate::ui::{Choice, PAGES, menu_boxes, power_icon_box};

/// Height of the strip left empty at the top: the rounded corners and the notch
/// of the panel hide what is drawn there.
pub(crate) const TOP: f32 = 56.0;
/// Top of the first card of the process page.
const CORES_TOP: f32 = TOP + 140.0;
/// Index of the live page.
pub const PULSE_PAGE: usize = 2;
// Status page: the header, then the cards, a bit closer together than elsewhere.
const BATTERY_TOP: f32 = TOP + 214.0;
const BATTERY_HEIGHT: f32 = 296.0;
const NETWORK_HEIGHT: f32 = 190.0;
const STATUS_GAP: f32 = 10.0;
const SYSTEM_TOP: f32 = BATTERY_TOP + BATTERY_HEIGHT + NETWORK_HEIGHT + 2.0 * STATUS_GAP;

pub struct Painter {
    pub(crate) fonts: Fonts,
    /// Pixel map of the live page, built when first drawn.
    pub(crate) reactor: Option<Reactor>,
    config: Config,
}

fn usage_colour(percent: f64) -> Rgb {
    if percent < 50.0 {
        OK
    } else if percent < 85.0 {
        WARN
    } else {
        BAD
    }
}

fn memory_text(used: u64, total: u64) -> String {
    format!(
        "{} / {}",
        human_bytes(used as f64),
        human_bytes(total as f64)
    )
}

fn fraction(used: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        used as f64 / total as f64
    }
}

impl Painter {
    pub fn new(fonts: Fonts, config: Config) -> Self {
        Self {
            fonts,
            reactor: None,
            config,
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

    fn bar(c: &mut Canvas, rect: Rect, value: f64, colour: Rgb, band: Option<(f64, f64)>) {
        let Rect { x0, y0, x1, y1 } = rect;
        let r = ((y1 - y0) / 2.0).floor();
        c.rounded_rect(rect, r, TRACK);
        if let Some((low, high)) = band {
            let at = |v: f64| x0 + (x1 - x0) * v as f32;
            c.rect(Rect::new(at(low), y0, at(high), y1), BAND);
        }
        let value = value.clamp(0.0, 1.0) as f32;
        if value > 0.0 {
            let end = (x0 + 2.0 * r).max(x0 + (x1 - x0) * value);
            c.rounded_rect(Rect::new(x0, y0, end, y1), r, colour);
        }
    }

    fn chart(
        c: &mut Canvas,
        rect: Rect,
        values: &VecDeque<f64>,
        colour: Rgb,
        band: Option<(f64, f64)>,
    ) {
        let Rect { x0, y0, x1, y1 } = rect;
        // Every series is a percentage.
        let level = |v: f64| y1 - (y1 - y0) * (v.clamp(0.0, 100.0) / 100.0) as f32;
        if let Some((low, high)) = band {
            for limit in [low, high] {
                c.polyline(&[(x0, level(limit)), (x1, level(limit))], BAND, 2.0);
            }
        }
        if values.len() < 2 {
            c.polyline(&[(x0, y1), (x1, y1)], TRACK, 2.0);
            return;
        }
        let step = (x1 - x0) / (history::LEN - 1) as f32;
        let start = x1 - step * (values.len() - 1) as f32;
        let points: Vec<(f32, f32)> = values
            .iter()
            .enumerate()
            .map(|(i, &v)| (start + i as f32 * step, level(v)))
            .collect();
        c.polyline(&points, colour, 3.0);
    }

    /// Returns the left and right edges and the top of the card content.
    fn card(
        &mut self,
        c: &mut Canvas,
        y: f32,
        height: f32,
        title: &str,
        badge: Option<(&str, Rgb)>,
    ) -> (f32, f32, f32) {
        let (x0, x1) = (MARGIN, c.width() as f32 - MARGIN);
        c.rounded_rect(Rect::new(x0, y, x1, y + height), RADIUS, CARD);
        self.text(
            c,
            x0 + CARD_PAD,
            y + CARD_PAD,
            &title.to_uppercase(),
            Style::Small,
            DIM,
        );
        if let Some((badge, colour)) = badge {
            self.text_right(c, x1 - CARD_PAD, y + CARD_PAD, badge, Style::Small, colour);
        }
        (x0 + CARD_PAD, x1 - CARD_PAD, y + CARD_PAD + 40.0)
    }

    fn metric(
        &mut self,
        c: &mut Canvas,
        (x0, x1, y): (f32, f32, f32),
        label: &str,
        value: &str,
        filled: f64,
        colour: Rgb,
    ) {
        self.text(c, x0, y, label, Style::Text, DIM);
        self.text_right(c, x1, y, value, Style::Value, FG);
        Self::bar(
            c,
            Rect::new(x0, y + 40.0, x1, y + 50.0),
            filled,
            colour,
            None,
        );
    }

    fn cpu_row(&mut self, c: &mut Canvas, row: (f32, f32, f32), label: &str, percent: f64) {
        let colour = if percent < 70.0 {
            OK
        } else if percent < 90.0 {
            WARN
        } else {
            BAD
        };
        let value = format!("{percent:.0}%");
        self.metric(c, row, label, &value, percent / 100.0, colour);
    }

    /// Redraw the processor gauge of a status page, leaving the rest as it is.
    pub fn cpu(&mut self, c: &mut Canvas, cpus: usize, percent: f64) {
        let (x0, x1) = (MARGIN + CARD_PAD, c.width() as f32 - MARGIN - CARD_PAD);
        let y = SYSTEM_TOP + CARD_PAD + 40.0;
        c.rect(Rect::new(x0, y, x1, y + 52.0), CARD);
        self.cpu_row(c, (x0, x1, y), &text::cpu(cpus), percent);
    }

    fn signal_icon(c: &mut Canvas, x: f32, y: f32, level: f64) {
        for i in 0..4 {
            let height = 8.0 + i as f32 * 7.0;
            let left = x + i as f32 * 12.0;
            let colour = if level > f64::from(i) / 4.0 + 0.01 {
                OK
            } else {
                TRACK
            };
            c.rounded_rect(Rect::new(left, y - height, left + 8.0, y), 2.0, colour);
        }
    }

    pub fn status(&mut self, c: &mut Canvas, s: &Status, history: &History) {
        c.clear(BG);
        let width = c.width() as f32;
        let (left, right) = (MARGIN + 8.0, width - MARGIN - 8.0);

        // Header: clock, date, host.
        self.text(c, left, TOP + 36.0, &s.time, Style::Clock, FG);
        self.text_right(c, right, TOP + 58.0, &s.host, Style::Value, ACCENT);
        self.text_right(
            c,
            right,
            TOP + 100.0,
            &text::up(&s.uptime),
            Style::Small,
            DIM,
        );
        self.text(c, left + 4.0, TOP + 160.0, &s.date, Style::Value, DIM);
        let mut y = BATTERY_TOP;

        // Battery card.
        let b = &s.battery;
        let (state, colour) = match b.state {
            ChargeState::Paused => (text::PAUSED, ACCENT),
            ChargeState::Charging => (text::CHARGING, OK),
            ChargeState::Full => (text::FULL, OK),
            ChargeState::Discharging => (text::DISCHARGING, WARN),
        };
        let (x0, x1, cy) = self.card(c, y, BATTERY_HEIGHT, text::BATTERY, Some((state, colour)));
        let (low, high) = (self.config.charge_low, self.config.charge_high);
        self.text(c, x0, cy, &format!("{}%", b.capacity), Style::Big, FG);
        self.text_right(
            c,
            x1,
            cy + 4.0,
            &text::charge_range(low, high),
            Style::Text,
            DIM,
        );
        let detail = format!("{:.2} V · {:+} mA · {:.1} °C", b.voltage, b.current, b.temp);
        self.text_right(c, x1, cy + 40.0, &detail, Style::Small, DIM);
        let band = (low as f64, high as f64);
        Self::bar(
            c,
            Rect::new(x0, cy + 92.0, x1, cy + 112.0),
            b.capacity as f64 / 100.0,
            colour,
            Some((band.0 / 100.0, band.1 / 100.0)),
        );
        Self::chart(
            c,
            Rect::new(x0, cy + 128.0, x1, cy + 200.0),
            &history.battery,
            colour,
            Some(band),
        );
        self.text(c, x0, cy + 208.0, text::HISTORY, Style::Small, DIM);
        y += BATTERY_HEIGHT + STATUS_GAP;

        // Network card.
        let n = &s.network;
        let (x0, x1, cy) = self.card(c, y, NETWORK_HEIGHT, text::NETWORK, None);
        if !n.ssid.is_empty() && !n.ip.is_empty() {
            Self::signal_icon(c, x1 - 44.0, cy - 14.0, n.signal);
            self.text(c, x0, cy, &n.ssid, Style::Value, FG);
            self.text(c, x0, cy + 44.0, &n.ip, Style::Value, ACCENT);
            let rates = format!("↓ {}/s    ↑ {}/s", human_bytes(n.rx), human_bytes(n.tx));
            self.text(c, x0, cy + 92.0, &rates, Style::Text, DIM);
        } else {
            self.text(c, x0, cy, text::NO_WIFI, Style::Value, BAD);
        }
        y += NETWORK_HEIGHT + STATUS_GAP;

        // System card.
        let sy = &s.system;
        let rows = 2 + sy.disks.len();
        let height = 40.0 + CARD_PAD + rows as f32 * ROW + 92.0;
        let (x0, x1, mut cy) = self.card(c, y, height, text::SYSTEM, None);
        let cpu_label = text::cpu(sy.cpus);
        self.cpu_row(c, (x0, x1, cy), &cpu_label, sy.cpu);
        cy += ROW;
        let value = memory_text(sy.mem_used, sy.mem_total);
        self.metric(
            c,
            (x0, x1, cy),
            text::MEMORY,
            &value,
            fraction(sy.mem_used, sy.mem_total),
            ACCENT,
        );
        cy += ROW;
        for disk in &sy.disks {
            let value = text::free(&human_bytes(disk.free as f64));
            self.metric(
                c,
                (x0, x1, cy),
                &text::disk(&disk.mount),
                &value,
                fraction(disk.used, disk.total),
                ACCENT,
            );
            cy += ROW;
        }
        Self::chart(
            c,
            Rect::new(x0, cy + 4.0, x1, cy + 58.0),
            &history.cpu,
            ACCENT,
            None,
        );
        let caption = format!("{cpu_label} · {}", text::HISTORY);
        self.text(c, x0, cy + 64.0, &caption, Style::Small, DIM);
        y += height + STATUS_GAP;

        // Temperatures card: one chip per sensor.
        let temps: Vec<(&str, f64)> = sy
            .temps
            .iter()
            .filter_map(|&(label, t)| Some((label, t?)))
            .collect();
        if !temps.is_empty() {
            let height = 40.0 + CARD_PAD + 84.0;
            let (x0, x1, cy) = self.card(c, y, height, text::TEMPERATURES, None);
            let column = (x1 - x0) / temps.len() as f32;
            for (i, (label, t)) in temps.into_iter().enumerate() {
                let cx = x0 + column * i as f32;
                let colour = if t < 60.0 {
                    OK
                } else if t < 75.0 {
                    WARN
                } else {
                    BAD
                };
                self.text(c, cx, cy, &format!("{t:.0}°"), Style::Value, colour);
                self.text(c, cx, cy + 40.0, label, Style::Small, DIM);
            }
            y += height + STATUS_GAP;
        }

        // Services card.
        let (x0, _, cy) = self.card(c, y, 40.0 + CARD_PAD + 50.0, text::SERVICES, None);
        let mut x = x0;
        for (name, up) in &s.services {
            let (dot, label) = if *up { (OK, FG) } else { (BAD, BAD) };
            c.ellipse(Rect::new(x, cy + 6.0, x + 16.0, cy + 22.0), dot);
            self.text(c, x + 26.0, cy, name, Style::Text, label);
            x += 26.0 + self.fonts.width(Style::Text, name) + 34.0;
        }

        self.footer(c, &text::updated(&s.clock), 0);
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
            // Replaces the "updated at" line of the footer.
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
    fn fit(&self, command: &str, style: Style, max: f32) -> String {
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

    /// Per-core gauges, two columns. Returns the height of the card.
    fn cores_card(&mut self, c: &mut Canvas, y: f32, cores: &[Core]) -> f32 {
        let rows = cores.len().div_ceil(2);
        let height = 40.0 + CARD_PAD + rows as f32 * 44.0 + 4.0;
        let (x0, x1, cy) = self.card(c, y, height, text::CORES, None);
        let column = (x1 - x0 - 30.0) / 2.0;
        for (i, core) in cores.iter().enumerate() {
            let cx = x0 + (i / rows) as f32 * (column + 30.0);
            let ry = cy + (i % rows) as f32 * 44.0;
            self.text(c, cx, ry, &core.number.to_string(), Style::MonoBold, DIM);
            let gauge = Rect::new(cx + 26.0, ry + 6.0, cx + column - 120.0, ry + 20.0);
            Self::bar(c, gauge, core.usage / 100.0, usage_colour(core.usage), None);
            let label = if core.freq > 0 {
                format!("{:3.0}% {:.1}G", core.usage, core.freq as f64 / 1000.0)
            } else {
                format!("{:3.0}%", core.usage)
            };
            self.text_right(c, cx + column, ry, &label, Style::Mono, FG);
        }
        height
    }

    /// Redraw the core gauges of a process page, leaving the rest as it is.
    pub fn cores(&mut self, c: &mut Canvas, cores: &[Core]) {
        let rows = cores.len().div_ceil(2);
        let bottom = CORES_TOP + 40.0 + CARD_PAD + rows as f32 * 44.0 + 4.0;
        c.rect(Rect::new(0.0, CORES_TOP, c.width() as f32, bottom), BG);
        self.cores_card(c, CORES_TOP, cores);
    }

    pub fn processes(&mut self, c: &mut Canvas, p: &ProcessTable) {
        c.clear(BG);
        let (width, screen_height) = (c.width() as f32, c.height() as f32);
        let (left, right) = (MARGIN + 8.0, width - MARGIN - 8.0);
        self.text(c, left, TOP + 40.0, text::PROCESSES, Style::Big, FG);
        self.text_right(c, right, TOP + 52.0, &p.clock, Style::Value, ACCENT);
        self.text_right(
            c,
            right,
            TOP + 92.0,
            &text::tasks(p.total, p.running),
            Style::Small,
            DIM,
        );
        let mut y = CORES_TOP;

        y += self.cores_card(c, y, &p.cores) + GAP;

        // Memory and swap.
        let height = 40.0 + CARD_PAD + 2.0 * ROW - 6.0;
        let (x0, x1, cy) = self.card(c, y, height, text::MEMORY_SWAP, None);
        let value = memory_text(p.mem_used, p.mem_total);
        self.metric(
            c,
            (x0, x1, cy),
            text::MEMORY,
            &value,
            fraction(p.mem_used, p.mem_total),
            ACCENT,
        );
        let value = if p.swap_total > 0 {
            memory_text(p.swap_used, p.swap_total)
        } else {
            text::SWAP_OFF.to_string()
        };
        self.metric(
            c,
            (x0, x1, cy + ROW),
            text::SWAP,
            &value,
            fraction(p.swap_used, p.swap_total),
            WARN,
        );
        y += height + GAP;

        // Process table.
        let bottom = screen_height - 120.0;
        let (x0, x1, cy) = self.card(c, y, bottom - y, text::PROCESSES, None);
        self.text(c, x0, cy, text::COL_PID, Style::MonoBold, DIM);
        self.text(c, x0 + 84.0, cy, text::COL_USER, Style::MonoBold, DIM);
        self.text_right(c, x0 + 250.0, cy, text::COL_CPU, Style::MonoBold, DIM);
        self.text_right(c, x0 + 350.0, cy, text::COL_MEM, Style::MonoBold, DIM);
        self.text(c, x0 + 372.0, cy, text::COL_CMD, Style::MonoBold, DIM);
        let row = 34.0;
        let mut ry = cy + 38.0;
        for (i, process) in p.processes.iter().enumerate() {
            if ry + row > bottom - CARD_PAD {
                break;
            }
            if i % 2 == 0 {
                c.rounded_rect(
                    Rect::new(x0 - 10.0, ry - 4.0, x1 + 10.0, ry + row - 6.0),
                    8.0,
                    ROW_STRIPE,
                );
            }
            let ink = if process.kernel { DIM } else { FG };
            self.text(c, x0, ry, &process.pid.to_string(), Style::Mono, DIM);
            let user: String = process.user.chars().take(8).collect();
            let user_colour = if process.user == "root" { DIM } else { ACCENT };
            self.text(c, x0 + 84.0, ry, &user, Style::Mono, user_colour);
            let cpu_colour = if process.cpu >= 1.0 {
                usage_colour(process.cpu)
            } else {
                DIM
            };
            self.text_right(
                c,
                x0 + 250.0,
                ry,
                &format!("{:.1}", process.cpu),
                Style::MonoBold,
                cpu_colour,
            );
            let memory = human_bytes(process.rss as f64).replace(' ', "");
            self.text_right(c, x0 + 350.0, ry, &memory, Style::Mono, ink);
            let command = self.fit(&process.command, Style::Mono, x1 - (x0 + 372.0));
            self.text(c, x0 + 372.0, ry, &command, Style::Mono, ink);
            ry += row;
        }

        self.footer(c, "", 1);
    }
}
