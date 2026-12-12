//! Layout of the process page.

use crate::canvas::{Canvas, Rect, Style};
use crate::data::ProcessTable;
use crate::format::human_bytes;
use crate::painter::{PAD, PROCESSES_PAGE, Painter, Part, TOP, fraction, load_colour};
use crate::pulse::{Pulse, Row, Table};
use crate::raster;
use crate::text;
use crate::theme::*;

const CORES_CARD: (f32, f32) = (TOP + 120.0, TOP + 444.0);
/// Top and bottom of the core columns.
const COLUMNS: (f32, f32) = (CORES_CARD.0 + 82.0, CORES_CARD.0 + 262.0);
const MEMORY_CARD: (f32, f32) = (TOP + 460.0, TOP + 588.0);
const ROW: f32 = 33.0;

fn table_card(height: f32) -> (f32, f32) {
    (MEMORY_CARD.1 + 16.0, height - 120.0)
}

/// Left edge and width of the slot of core `i` of `count`.
fn slot(width: f32, i: usize, count: usize) -> (f32, f32) {
    let (x0, x1) = (MARGIN + PAD, width - MARGIN - PAD);
    let wide = (x1 - x0) / count.max(1) as f32;
    (x0 + wide * i as f32, wide)
}

impl Painter {
    /// The whole process page.
    pub fn processes(&mut self, c: &mut Canvas, pulse: &Pulse) {
        c.clear(BG);
        let width = c.width() as f32;
        self.text(c, MARGIN + 8.0, TOP + 22.0, text::PROCESSES, Style::Big, FG);
        if let Some(table) = &pulse.table {
            let p = &table.data;
            let line = format!("{} · {}", p.clock, text::tasks(p.total, p.running));
            self.text(c, MARGIN + 8.0, TOP + 92.0, &line, Style::Small, DIM);
        }

        self.panel(c, CORES_CARD);
        let (x0, x1) = (MARGIN + PAD, width - MARGIN - PAD);
        let y = CORES_CARD.0 + PAD;
        self.text(c, x0, y, text::CORES, Style::Small, DIM);
        self.text_right(c, x1, y, text::CORES_LEGEND, Style::Small, DIM);
        for (i, core) in pulse.cores.iter().enumerate() {
            let (left, wide) = slot(width, i, pulse.cores.len());
            let middle = (left + wide / 2.0).floor();
            let colour = if core.big { BIG_HIGH } else { LITTLE_HIGH };
            let ghz = format!("{:.1}", core.mhz as f64 / 1000.0);
            self.text_center(c, middle, COLUMNS.1 + 22.0, &ghz, Style::MonoBold, colour);
            let number = core.number.to_string();
            self.text_center(c, middle, COLUMNS.1 + 48.0, &number, Style::Small, DIM);
        }

        if let Some(table) = &pulse.table {
            self.memory_card(c, &table.data);
        }
        self.table_head(c);
        self.footer(c, "", PROCESSES_PAGE);
        self.processes_frame(c, pulse, Part::All);
    }

    fn memory_card(&mut self, c: &mut Canvas, p: &ProcessTable) {
        let width = c.width() as f32;
        self.panel(c, MEMORY_CARD);
        let (x0, x1) = (MARGIN + PAD, width - MARGIN - PAD);
        let memory = (text::MEMORY, p.mem_used, p.mem_total);
        let swap = (text::SWAP, p.swap_used, p.swap_total);
        for (row, (label, used, total)) in [memory, swap].into_iter().enumerate() {
            let y = MEMORY_CARD.0 + 16.0 + row as f32 * 54.0;
            let value = if total > 0 {
                format!(
                    "{} / {}",
                    human_bytes(used as f64),
                    human_bytes(total as f64)
                )
            } else {
                text::SWAP_OFF.to_string()
            };
            self.text(c, x0, y, label, Style::Small, DIM);
            self.text_right(c, x1, y, &value, Style::Small, FG);
            let track = Rect::new(x0, y + 30.0, x1, y + 40.0);
            c.rounded_rect(track, 5.0, TRACK_LOW);
            let part = fraction(used, total);
            if part > 0.0 {
                let colour = load_colour(part);
                let end = (x0 + 10.0).max(x0 + (x1 - x0) * part as f32);
                let halo = Rect::new(x0 - 3.0, y + 27.0, end + 3.0, y + 43.0);
                c.rounded_rect(halo, 8.0, raster::mix(CARD, colour, 45));
                c.rounded_rect(Rect::new(x0, y + 30.0, end, y + 40.0), 5.0, colour);
            }
        }
    }

    /// Card and column titles of the process table.
    fn table_head(&mut self, c: &mut Canvas) {
        let card = table_card(c.height() as f32);
        self.panel(c, card);
        let x0 = MARGIN + PAD;
        let y = card.0 + PAD - 2.0;
        self.text(c, x0, y, text::COL_PID, Style::MonoBold, DIM);
        self.text(c, x0 + 84.0, y, text::COL_USER, Style::MonoBold, DIM);
        self.text_right(c, x0 + 250.0, y, text::COL_CPU, Style::MonoBold, DIM);
        self.text_right(c, x0 + 350.0, y, text::COL_MEM, Style::MonoBold, DIM);
        self.text(c, x0 + 372.0, y, text::COL_CMD, Style::MonoBold, DIM);
    }

    /// The busiest processes, each with a bar as long as its share of a core.
    /// Repaints the whole table when `all`, else only the rows that changed;
    /// returns the boxes repainted.
    fn table_rows(&mut self, c: &mut Canvas, table: &Table, all: bool) -> Vec<Rect> {
        let (width, height) = (c.width() as f32, c.height() as f32);
        let card = table_card(height);
        let (x0, x1) = (MARGIN + PAD, width - MARGIN - PAD);
        let first = card.0 + PAD - 2.0 + 36.0;
        let mut rows: Vec<&Row> = table.rows.iter().filter(|r| all || r.changed).collect();
        let mut drawn = Vec::new();
        if all {
            let area = Rect::new(x0 - 12.0, first - 5.0, x1 + 12.0, card.1 - 8.0);
            c.rect(area, CARD);
            drawn.push(area);
        }
        // Rows on their way up pass over the ones going down.
        rows.sort_by(|a, b| {
            let rise = |r: &Row| r.place - r.index as f64;
            rise(a).total_cmp(&rise(b))
        });
        for row in rows {
            let ry = (first + row.place as f32 * ROW).round();
            if ry + ROW > card.1 - 8.0 {
                continue;
            }
            let stripe = Rect::new(x0 - 10.0, ry - 4.0, x1 + 10.0, ry + ROW - 6.0);
            self.table_row(c, table, row, stripe);
            if !all {
                drawn.push(stripe);
            }
        }
        drawn
    }

    fn table_row(&mut self, c: &mut Canvas, table: &Table, row: &Row, stripe: Rect) {
        let (x0, x1, ry) = (stripe.x0 + 10.0, stripe.x1 - 10.0, stripe.y0 + 4.0);
        let process = &table.data.processes[row.index];
        let base = if row.index.is_multiple_of(2) {
            ROW_STRIPE
        } else {
            CARD
        };
        c.rect(stripe, CARD);
        c.rounded_rect(stripe, 8.0, base);
        let share = row.share as f32;
        if share >= 0.005 {
            let colour = load_colour(row.share);
            let end = stripe.x0 + (stripe.x1 - stripe.x0) * share.max(0.02);
            let bar = Rect::new(stripe.x0, stripe.y0, end, stripe.y1);
            c.rounded_rect(bar, 8.0, raster::mix(base, colour, 55));
            c.rect(Rect::new(end - 3.0, stripe.y0, end, stripe.y1), colour);
        }
        let ink = if process.kernel { DIM } else { FG };
        self.text(c, x0, ry, &process.pid.to_string(), Style::Mono, DIM);
        let user: String = process.user.chars().take(8).collect();
        let user_colour = if process.user == "root" { DIM } else { ACCENT };
        self.text(c, x0 + 84.0, ry, &user, Style::Mono, user_colour);
        let cpu_colour = if row.cpu >= 1.0 {
            load_colour(row.cpu / 100.0)
        } else {
            DIM
        };
        let cpu = format!("{:.1}", row.cpu);
        self.text_right(c, x0 + 250.0, ry, &cpu, Style::MonoBold, cpu_colour);
        let memory = human_bytes(process.rss as f64).replace(' ', "");
        self.text_right(c, x0 + 350.0, ry, &memory, Style::Mono, ink);
        let command = self.fit(&process.command, Style::Mono, x1 - (x0 + 372.0));
        self.text(c, x0 + 372.0, ry, &command, Style::Mono, ink);
    }

    /// Frames per second, large, at the top right.
    fn frame_rate(&mut self, c: &mut Canvas, fps: f64) -> Rect {
        let right = c.width() as f32 - MARGIN - 8.0;
        let area = Rect::new(right - 260.0, TOP + 18.0, right, TOP + 116.0);
        c.rect(area, BG);
        let colour = if fps >= 24.0 {
            OK
        } else if fps >= 15.0 {
            WARN
        } else {
            BAD
        };
        let value = if fps > 0.0 {
            format!("{fps:.0}")
        } else {
            "–".into()
        };
        self.text_right(c, right - 58.0, TOP + 10.0, &value, Style::Clock, colour);
        self.text_right(c, right, TOP + 72.0, text::FPS, Style::Value, DIM);
        area
    }

    /// The moving parts: frame rate, core columns, and the rows while they move.
    pub(crate) fn processes_frame(
        &mut self,
        c: &mut Canvas,
        pulse: &Pulse,
        part: Part,
    ) -> Vec<Rect> {
        let width = c.width() as f32;
        let mut drawn = vec![self.frame_rate(c, pulse.fps)];
        let area = Rect::new(
            MARGIN + PAD - 4.0,
            COLUMNS.0 - 30.0,
            width - MARGIN - PAD + 4.0,
            COLUMNS.1,
        );
        c.rect(area, CARD);
        for (i, core) in pulse.cores.iter().enumerate() {
            let (left, wide) = slot(width, i, pulse.cores.len());
            let middle = (left + wide / 2.0).floor();
            let half = (wide * 0.34).floor();
            let (low, high) = if core.big {
                (BIG_LOW, BIG_HIGH)
            } else {
                (LITTLE_LOW, LITTLE_HIGH)
            };
            let column = Rect::new(middle - half, COLUMNS.0, middle + half, COLUMNS.1);
            let usage = core.usage;
            raster::column(c, column, usage.shown, usage.peak, low, high, CARD);
            let percent = format!("{:.0}%", 100.0 * usage.shown);
            self.text_center(c, middle, COLUMNS.0 - 18.0, &percent, Style::Small, FG);
        }
        drawn.push(area);
        if let Some(table) = &pulse.table {
            let all = part == Part::All || pulse.table_moved;
            drawn.extend(self.table_rows(c, table, all));
        }
        drawn
    }
}
