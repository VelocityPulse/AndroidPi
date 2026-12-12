//! Pixel by pixel drawing of the animated parts of the live page. Each function
//! repaints its whole area, so a frame needs no clearing beforehand.

use std::f32::consts::{PI, TAU};

use crate::canvas::{Canvas, Rect};
use crate::theme::*;

/// `over` on top of `under`, `alpha` out of 255.
#[inline]
pub fn mix(under: Rgb, over: Rgb, alpha: u32) -> Rgb {
    let channel = |u: u8, o: u8| {
        let value = u32::from(o) * alpha + u32::from(u) * (255 - alpha);
        // Division by 255, rounded.
        ((value + 128 + ((value + 128) >> 8)) >> 8) as u8
    };
    Rgb(
        channel(under.0, over.0),
        channel(under.1, over.1),
        channel(under.2, over.2),
    )
}

#[inline]
fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0) as u8
}

// Radii of the reactor, in pixels.
pub const DISC: f32 = 128.0;
const SWEEP: (f32, f32) = (134.0, 140.0);
const CELLS: (f32, f32) = (152.0, 282.0);
/// Boxes `Reactor::bounds` cuts the circle into.
pub const BANDS: usize = 8;
/// Cells per core.
pub const SEGMENTS: usize = 12;
const SEGMENT_GAP: f32 = 3.0;
/// Pixels between two sectors.
const SECTOR_GAP: f32 = 12.0;

/// Levels of the antialiased edges and halos; each sector cell has a table of
/// ready-made colours for them.
const LEVELS: usize = 32;

/// Pixels of one cell in a row, fully covered.
struct Run {
    at: u32,
    len: u16,
    cell: u16,
}

/// A pixel on the edge of a cell, or in its halo.
struct Edge {
    at: u32,
    /// Index in the table of colours.
    colour: u32,
}

struct Ring {
    at: u32,
    /// Fraction of a turn.
    angle: u16,
    shape: u8,
}

/// A row of the central disc, never changing: copied as it is.
struct Span {
    at: u32,
    /// Range in `Reactor::disc_pixels`.
    from: u32,
    len: u32,
}

/// Which pixel belongs to which part of the reactor, worked out once.
pub struct Reactor {
    cores: usize,
    runs: Vec<Run>,
    edges: Vec<Edge>,
    ring: Vec<Ring>,
    disc: Vec<Span>,
    disc_pixels: Vec<[u8; 4]>,
}

/// What one sector shows.
#[derive(Clone, Copy, Default)]
pub struct Sector {
    /// 0 to 1.
    pub usage: f64,
    pub peak: f64,
    pub big: bool,
}

/// Colours of the cells from the centre outwards.
fn cell_colour(big: bool, segment: usize) -> Rgb {
    let part = segment as f32 / (SEGMENTS - 1) as f32;
    let (from, to) = if big {
        (BIG_LOW, BIG_HIGH)
    } else {
        (LITTLE_LOW, LITTLE_HIGH)
    };
    mix(from, to, u32::from(byte(part)))
}

#[inline]
fn opaque(rgb: Rgb) -> [u8; 4] {
    [rgb.0, rgb.1, rgb.2, 255]
}

/// Strength, 0 to 255, of level `i` of `LEVELS`.
fn level(i: usize) -> u32 {
    (i * 255 / (LEVELS - 1)) as u32
}

impl Reactor {
    pub fn new(width: u32, height: u32, cx: f32, cy: f32, cores: usize) -> Self {
        let cores = cores.clamp(1, 64);
        let sector_angle = TAU / cores as f32;
        let pitch = (CELLS.1 - CELLS.0 + SEGMENT_GAP) / SEGMENTS as f32;
        let thickness = pitch - SEGMENT_GAP;
        let mut reactor = Self {
            cores,
            runs: vec![],
            edges: vec![],
            ring: vec![],
            disc: vec![],
            disc_pixels: vec![],
        };
        let reach = CELLS.1 + 8.0;
        let rows = (cy - reach).max(0.0) as u32..((cy + reach) as u32).min(height);
        for y in rows {
            for x in (cx - reach).max(0.0) as u32..((cx + reach) as u32).min(width) {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let r = dx.hypot(dy);
                let at = y * width + x;
                // Clockwise from twelve o'clock.
                let angle = (dx.atan2(-dy) + TAU) % TAU;
                if r < DISC + 0.5 {
                    let glow = (r / DISC).powi(3);
                    let colour = mix(DISC_INNER, DISC_OUTER, u32::from(byte(glow)));
                    let colour = mix(BG, colour, u32::from(byte(DISC + 0.5 - r)));
                    reactor.disc_pixel(at, colour);
                } else if r > SWEEP.0 - 1.0 && r < SWEEP.1 + 1.0 {
                    let shape = byte((r - SWEEP.0 + 0.5).min(SWEEP.1 - r + 0.5));
                    reactor.ring.push(Ring {
                        at,
                        angle: (angle / TAU * 65535.0) as u16,
                        shape,
                    });
                } else if r > CELLS.0 - 7.0 && r < CELLS.1 + 7.0 {
                    let sector = ((angle / sector_angle) as usize).min(cores - 1);
                    let inside = angle - sector as f32 * sector_angle;
                    // Distance to the nearest side of the sector, negative in
                    // the gap.
                    let to_side = inside.min(sector_angle - inside).min(PI / 2.0);
                    let side = r * to_side.sin() - SECTOR_GAP / 2.0;
                    let segment = (((r - CELLS.0 + SEGMENT_GAP / 2.0) / pitch).floor() as isize)
                        .clamp(0, SEGMENTS as isize - 1) as usize;
                    let from = CELLS.0 + segment as f32 * pitch;
                    // Signed distance to the cell: positive inside.
                    let distance = (r - from).min(from + thickness - r).min(side);
                    let cell = sector * SEGMENTS + segment;
                    let table = cell * 2 * LEVELS;
                    let steps = (LEVELS - 1) as f32;
                    let shape = ((distance + 0.5).clamp(0.0, 1.0) * steps).round() as usize;
                    if shape == LEVELS - 1 {
                        reactor.solid_pixel(at, cell as u16);
                    } else if shape > 0 {
                        reactor.edges.push(Edge {
                            at,
                            colour: (table + shape) as u32,
                        });
                    } else {
                        let halo = 0.34 * (distance / 3.0).exp();
                        let halo = (halo.min(1.0) * steps).round() as usize;
                        if halo > 0 {
                            reactor.edges.push(Edge {
                                at,
                                colour: (table + LEVELS + halo) as u32,
                            });
                        }
                    }
                }
            }
        }
        reactor
    }

    fn solid_pixel(&mut self, at: u32, cell: u16) {
        match self.runs.last_mut() {
            Some(run) if run.cell == cell && run.at + u32::from(run.len) == at => run.len += 1,
            _ => self.runs.push(Run { at, len: 1, cell }),
        }
    }

    fn disc_pixel(&mut self, at: u32, colour: Rgb) {
        let from = self.disc_pixels.len() as u32;
        self.disc_pixels.push(opaque(colour));
        match self.disc.last_mut() {
            Some(span) if span.at + span.len == at => span.len += 1,
            _ => self.disc.push(Span { at, from, len: 1 }),
        }
    }

    pub fn cores(&self) -> usize {
        self.cores
    }

    /// Screen boxes covering everything `draw` paints, around (`cx`, `cy`):
    /// bands following the circle, so that little else gets copied.
    pub fn bounds(cx: f32, cy: f32) -> [Rect; BANDS] {
        let r = CELLS.1 + 8.0;
        let height = 2.0 * r / BANDS as f32;
        std::array::from_fn(|i| {
            let top = -r + height * i as f32;
            let (top, bottom) = (top.floor(), (top + height).ceil());
            // The widest row of the band is the one nearest the centre.
            let nearest = top.max(0.0).min(bottom);
            let half = (r * r - nearest * nearest).max(0.0).sqrt().ceil();
            Rect::new(cx - half, cy + top, cx + half, cy + bottom)
        })
    }

    /// The canvas must be the size given to `new`.
    pub fn draw(&self, c: &mut Canvas, sectors: &[Sector], sweep: f64) {
        let mut solid = vec![[0; 4]; self.cores * SEGMENTS];
        let mut table = vec![[0; 4]; self.cores * SEGMENTS * 2 * LEVELS];
        for i in 0..self.cores {
            let s = sectors.get(i).copied().unwrap_or_default();
            let lit = s.usage.clamp(0.0, 1.0) * SEGMENTS as f64;
            let peak = (s.peak * SEGMENTS as f64).ceil() as usize;
            for segment in 0..SEGMENTS {
                let cell = i * SEGMENTS + segment;
                let colour = cell_colour(s.big, segment);
                let part = byte((lit - segment as f64) as f32);
                let mut shape = mix(TRACK_LOW, colour, u32::from(part));
                let mut halo = u32::from(part);
                if segment + 1 == peak && part < 128 {
                    shape = mix(colour, FG, 90);
                    halo = 200;
                }
                solid[cell] = opaque(shape);
                let (edges, halos) = table[cell * 2 * LEVELS..][..2 * LEVELS].split_at_mut(LEVELS);
                for (i, entry) in edges.iter_mut().enumerate() {
                    *entry = opaque(mix(BG, shape, level(i)));
                }
                for (i, entry) in halos.iter_mut().enumerate() {
                    *entry = opaque(mix(BG, colour, (level(i) * halo) >> 8));
                }
            }
        }
        let data = c.pixels_mut().as_chunks_mut::<4>().0;
        for run in &self.runs {
            let at = run.at as usize;
            data[at..at + usize::from(run.len)].fill(solid[usize::from(run.cell)]);
        }
        for edge in &self.edges {
            data[edge.at as usize] = table[edge.colour as usize];
        }
        // Two comets half a turn apart.
        let phase = (sweep.fract() * 65535.0) as u16;
        for p in &self.ring {
            let behind = u32::from(phase.wrapping_sub(p.angle)) % 32768;
            let tail = 255u32.saturating_sub(behind / 40);
            let colour = mix(TRACK_LOW, ACCENT, (tail * tail) >> 8);
            data[p.at as usize] = opaque(mix(BG, colour, u32::from(p.shape)));
        }
        for span in &self.disc {
            let (at, from, len) = (span.at as usize, span.from as usize, span.len as usize);
            data[at..at + len].copy_from_slice(&self.disc_pixels[from..from + len]);
        }
    }
}

/// Clip a box to the canvas, in whole pixels.
fn pixel_box(c: &Canvas, rect: Rect) -> (usize, usize, usize, usize) {
    let (x0, y0) = (rect.x0.max(0.0) as u32, rect.y0.max(0.0) as u32);
    let x1 = (rect.x1.max(0.0) as u32).min(c.width()).max(x0);
    let y1 = (rect.y1.max(0.0) as u32).min(c.height()).max(y0);
    (x0 as usize, y0 as usize, x1 as usize, y1 as usize)
}

/// Pixels on either side of a curve that its line and halo reach.
const REACH: f32 = 12.0;
/// Steps per pixel of the halo table.
const FINE: f32 = 4.0;

/// One column of a curve.
#[derive(Clone, Copy)]
struct Column {
    /// Height of the curve above the baseline, negative without data.
    top: f32,
    inverse: f32,
    /// Heights the line spans here, to join it to the previous column.
    low: f32,
    high: f32,
}

/// A filled curve with a glowing edge. `levels` holds one value from 0 to 1 per
/// column of `rect`, `None` where there is no data. The curve rises from the
/// bottom of the box, or hangs from its top when `hanging`. The background is
/// `under`.
pub fn area(
    c: &mut Canvas,
    rect: Rect,
    levels: &[Option<f64>],
    colour: Rgb,
    under: Rgb,
    hanging: bool,
) {
    let (x0, y0, x1, y1) = pixel_box(c, rect);
    let width = c.width() as usize;
    let height = (y1 - y0).max(1) as f32;
    // Height of the curve above the baseline, with room for the line.
    let rise = |v: f64| 1.5 + v.clamp(0.0, 1.0) as f32 * (height - 5.0);
    let mut previous = None;
    let columns: Vec<Column> = (0..x1 - x0)
        .map(|i| {
            let top = levels.get(i).copied().flatten().map(rise);
            let before: Option<f32> = previous.or(top);
            previous = top;
            let (top, before) = (top.unwrap_or(-1.0), before.unwrap_or(-1.0));
            Column {
                top,
                inverse: 1.0 / top.max(1.0),
                low: top.min(before),
                high: top.max(before),
            }
        })
        .collect();
    // Strength of the line and its halo by distance to it.
    let edge: Vec<u32> = (0..=(REACH * FINE) as usize)
        .map(|i| {
            let distance = i as f32 / FINE;
            u32::from(byte(2.0 - distance).max(byte(0.35 * (-distance / 4.0).exp())))
        })
        .collect();
    let blank = opaque(under);
    let data = c.pixels_mut().as_chunks_mut::<4>().0;
    for y in y0..y1 {
        let above = if hanging {
            (y - y0) as f32 + 0.5
        } else {
            (y1 - y) as f32 - 0.5
        };
        let row = &mut data[y * width + x0..y * width + x1];
        for (pixel, column) in row.iter_mut().zip(&columns) {
            if column.top < 0.0 || above - column.high >= REACH {
                *pixel = blank;
                continue;
            }
            let mut rgb = under;
            if above < column.top {
                let part = above * column.inverse;
                rgb = mix(rgb, colour, 15 + (87.0 * part * part) as u32);
            }
            let distance = (column.low - above).max(above - column.high).max(0.0);
            if distance < REACH {
                rgb = mix(rgb, colour, edge[(distance * FINE) as usize]);
            }
            *pixel = opaque(rgb);
        }
    }
}

/// A rounded tile filled up to `level` with a liquid whose surface moves. The
/// last argument is the colour around the tile and the one of its empty part.
#[allow(clippy::too_many_arguments)]
pub fn liquid(
    c: &mut Canvas,
    rect: Rect,
    radius: f32,
    level: f64,
    colour: Rgb,
    time: f64,
    (under, inside): (Rgb, Rgb),
) {
    let (x0, y0, x1, y1) = pixel_box(c, rect);
    let width = c.width() as usize;
    let surface = y1 as f32 - level.clamp(0.0, 1.0) as f32 * (y1 - y0) as f32;
    let time = (time % 3600.0) as f32;
    // (back wave, front wave, distance to the nearest upright side).
    let columns: Vec<(f32, f32, f32)> = (0..x1 - x0)
        .map(|i| {
            let along = i as f32;
            (
                surface - 3.0 + 5.0 * (along / 33.0 - time * 1.7).sin(),
                surface + 6.0 * (along / 47.0 + time * 2.3).sin(),
                (along + 0.5).min((x1 - x0) as f32 - along - 0.5),
            )
        })
        .collect();
    let data = c.pixels_mut().as_chunks_mut::<4>().0;
    for y in y0..y1 {
        let fy = y as f32 + 0.5;
        let downward = (fy - y0 as f32).min(y1 as f32 - fy);
        let ey = (radius - downward).max(0.0);
        let depth = ((fy - surface) / (y1 - y0) as f32).clamp(0.0, 1.0);
        let strength = u32::from(byte(0.42 - 0.22 * depth));
        let row = &mut data[y * width + x0..y * width + x1];
        for (pixel, &(back, front, inward)) in row.iter_mut().zip(&columns) {
            let mut rgb = inside;
            // Far above both waves there is only the card.
            if fy > back - 2.0 || fy > front - 2.0 {
                rgb = mix(rgb, colour, u32::from(byte(fy - back)) * 60 / 255);
                rgb = mix(rgb, colour, (u32::from(byte(fy - front)) * strength) / 255);
                let crest = 1.6 - (fy - front).abs();
                if crest > 0.0 {
                    rgb = mix(rgb, colour, u32::from(byte(crest)));
                }
            }
            if ey > 0.0 && inward < radius {
                let shape = byte(radius - (radius - inward).hypot(ey) + 0.5);
                rgb = mix(under, rgb, u32::from(shape));
            }
            *pixel = opaque(rgb);
        }
    }
}

/// Width of the halo around a ring or a column, in pixels.
const HALO: f32 = 7.0;

/// A donut gauge: `value` (0 to 1) of a turn lit from twelve o'clock, fading
/// from `from` to `to`, with round ends and a glow. Repaints the square of side
/// `2 * (radius + 7)` over `under`.
#[allow(clippy::too_many_arguments)]
pub fn ring(
    c: &mut Canvas,
    (cx, cy): (f32, f32),
    radius: f32,
    thickness: f32,
    value: f64,
    from: Rgb,
    to: Rgb,
    under: Rgb,
) {
    let value = value.clamp(0.0, 1.0) as f32;
    let half = thickness / 2.0;
    let middle = radius - half;
    let reach = radius + HALO;
    let (x0, y0, x1, y1) = pixel_box(c, Rect::new(cx - reach, cy - reach, cx + reach, cy + reach));
    let width = c.width() as usize;
    let end = value * TAU;
    // Centres of the round ends of the lit arc.
    let caps = [0.0, end].map(|a: f32| (middle * a.sin(), -middle * a.cos()));
    let data = c.pixels_mut().as_chunks_mut::<4>().0;
    for y in y0..y1 {
        let dy = y as f32 + 0.5 - cy;
        let row = &mut data[y * width + x0..y * width + x1];
        for (i, pixel) in row.iter_mut().enumerate() {
            let dx = (x0 + i) as f32 + 0.5 - cx;
            let r = dx.hypot(dy);
            // Positive inside the band of the ring.
            let band = half - (r - middle).abs();
            let mut rgb = under;
            if band > -HALO {
                rgb = mix(rgb, TRACK_LOW, u32::from(byte(band + 0.5)));
                if value > 0.0 {
                    let angle = (dx.atan2(-dy) + TAU) % TAU;
                    let mut lit = if angle <= end { band } else { -HALO };
                    for (px, py) in caps {
                        lit = lit.max(half - (dx - px).hypot(dy - py));
                    }
                    if lit > -HALO {
                        // The very start of the ring belongs to its first cap.
                        let part = if angle > end + (TAU - end) / 2.0 {
                            0.0
                        } else {
                            (angle / end).min(1.0)
                        };
                        let colour = mix(from, to, u32::from(byte(part)));
                        let strength = if lit > -0.5 {
                            byte(lit + 0.5).max(byte(0.34))
                        } else {
                            byte(0.34 * (1.0 + lit / HALO).powi(2))
                        };
                        rgb = mix(rgb, colour, u32::from(strength));
                    }
                }
            }
            *pixel = opaque(rgb);
        }
    }
}

/// Cells of a column gauge.
pub const STEPS: usize = 16;

/// A column of cells lit from the bottom up to `level`, with a mark at `peak`.
/// The glow reaches `HALO` pixels on both sides of `rect`.
pub fn column(c: &mut Canvas, rect: Rect, level: f64, peak: f64, low: Rgb, high: Rgb, under: Rgb) {
    let wide = Rect::new(rect.x0 - HALO, rect.y0, rect.x1 + HALO, rect.y1);
    let (x0, y0, x1, y1) = pixel_box(c, wide);
    let width = c.width() as usize;
    let gap = 3.0;
    let pitch = (rect.y1 - rect.y0 + gap) / STEPS as f32;
    let lit = level.clamp(0.0, 1.0) * STEPS as f64;
    let peak = (peak.clamp(0.0, 1.0) * STEPS as f64).ceil() as usize;
    let centre = (rect.x0 + rect.x1) / 2.0;
    let half = (rect.x1 - rect.x0) / 2.0;
    let data = c.pixels_mut().as_chunks_mut::<4>().0;
    for y in y0..y1 {
        // Height above the bottom of the column.
        let above = rect.y1 - y as f32 - 0.5;
        let step = ((above / pitch).floor().max(0.0) as usize).min(STEPS - 1);
        let inside = above - step as f32 * pitch;
        let covered = ((pitch - gap) - inside + 0.5)
            .min(inside + 0.5)
            .clamp(0.0, 1.0);
        let colour = mix(low, high, (step * 255 / (STEPS - 1)) as u32);
        let part = u32::from(byte((lit - step as f64) as f32));
        let mut cell = mix(TRACK_LOW, colour, part);
        let mut glow = part;
        if step + 1 == peak && part < 128 {
            cell = mix(colour, FG, 90);
            glow = 200;
        }
        let row = &mut data[y * width + x0..y * width + x1];
        for (i, pixel) in row.iter_mut().enumerate() {
            // Positive inside the column.
            let side = half - ((x0 + i) as f32 + 0.5 - centre).abs();
            let mut rgb = under;
            if side > -0.5 {
                let shape = covered * (side + 0.5).min(1.0);
                rgb = mix(rgb, cell, u32::from(byte(shape)));
            } else if covered > 0.0 {
                let halo = 0.3 * (1.0 + side / HALO).max(0.0).powi(2) * covered;
                rgb = mix(rgb, colour, (u32::from(byte(halo)) * glow) >> 8);
            }
            *pixel = opaque(rgb);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(c: &Canvas, x: u32, y: u32) -> Rgb {
        let at = ((y * c.width() + x) * 4) as usize;
        Rgb(c.pixels()[at], c.pixels()[at + 1], c.pixels()[at + 2])
    }

    #[test]
    fn mixing() {
        assert_eq!(mix(Rgb(10, 20, 30), Rgb(200, 100, 0), 0), Rgb(10, 20, 30));
        assert_eq!(
            mix(Rgb(10, 20, 30), Rgb(200, 100, 0), 255),
            Rgb(200, 100, 0)
        );
    }

    #[test]
    fn a_busy_core_lights_its_sector() {
        let reactor = Reactor::new(640, 640, 320.0, 320.0, 8);
        let mut c = Canvas::new(640, 640).unwrap();
        c.clear(BG);
        let idle = Sector::default();
        let mut sectors = [idle; 8];
        sectors[0].usage = 1.0;
        reactor.draw(&mut c, &sectors, 0.0);
        // The middle of the first cell of the first and of the fifth sectors.
        let r = CELLS.0 + 3.0;
        let at = |sector: f32| {
            let angle = (sector + 0.5) * TAU / 8.0;
            (
                (320.0 + r * angle.sin()) as u32,
                (320.0 - r * angle.cos()) as u32,
            )
        };
        let (x, y) = at(0.0);
        assert_eq!(pixel(&c, x, y), LITTLE_LOW);
        let (x, y) = at(4.0);
        assert_eq!(pixel(&c, x, y), TRACK_LOW);
    }

    #[test]
    fn rings_and_columns_light_up_to_their_value() {
        let mut c = Canvas::new(200, 200).unwrap();
        c.clear(BG);
        // A quarter turn: lit at one o'clock, dark at seven.
        ring(&mut c, (100.0, 100.0), 60.0, 14.0, 0.25, OK, OK, CARD);
        assert_eq!(pixel(&c, 126, 54), OK);
        assert_eq!(pixel(&c, 73, 146), TRACK_LOW);
        assert_eq!(pixel(&c, 100, 100), CARD);
        assert_eq!(pixel(&c, 10, 10), BG);
        ring(&mut c, (100.0, 100.0), 60.0, 14.0, 0.0, OK, OK, CARD);
        assert_eq!(pixel(&c, 126, 54), TRACK_LOW);

        column(
            &mut c,
            Rect::new(20.0, 20.0, 60.0, 180.0),
            0.5,
            0.5,
            OK,
            OK,
            CARD,
        );
        assert_eq!(pixel(&c, 40, 177), OK);
        assert_eq!(pixel(&c, 40, 24), TRACK_LOW);
    }

    #[test]
    fn curve_and_liquid_stay_in_their_box() {
        let mut c = Canvas::new(100, 60).unwrap();
        c.clear(BG);
        let levels: Vec<Option<f64>> = (0..80).map(|x| Some(f64::from(x) / 79.0)).collect();
        area(
            &mut c,
            Rect::new(10.0, 10.0, 90.0, 50.0),
            &levels,
            OK,
            CARD,
            false,
        );
        assert_eq!(pixel(&c, 9, 30), BG);
        assert_eq!(pixel(&c, 50, 50), BG);
        assert_eq!(pixel(&c, 15, 12), CARD);
        let tile = Rect::new(10.0, 10.0, 90.0, 50.0);
        liquid(&mut c, tile, 8.0, 0.5, OK, 1.0, (BG, CARD));
        assert_eq!(pixel(&c, 10, 10), BG);
        assert_eq!(pixel(&c, 50, 13), CARD);
        assert_ne!(pixel(&c, 50, 45), CARD);
    }
}
