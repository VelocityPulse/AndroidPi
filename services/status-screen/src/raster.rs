//! Pixel by pixel drawing of the animated parts of the live page. Each function
//! repaints its whole area, so a frame needs no clearing beforehand.

use std::f32::consts::{PI, TAU};

use crate::canvas::{Canvas, Rect};
use crate::theme::*;

/// `over` over `under`, `alpha` out of 255.
#[inline]
fn mix(under: Rgb, over: Rgb, alpha: u32) -> Rgb {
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
const SPEED: (f32, f32) = (290.0, 297.0);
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

struct Speed {
    at: u32,
    sector: u8,
    /// Position along the sector, 0 to 255.
    along: u8,
    shape: u8,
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
    speeds: Vec<Speed>,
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
    pub speed: f64,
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
            speeds: vec![],
            ring: vec![],
            disc: vec![],
            disc_pixels: vec![],
        };
        let reach = SPEED.1 + 8.0;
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
                } else if r > CELLS.0 - 7.0 && r < SPEED.1 + 1.0 {
                    let sector = ((angle / sector_angle) as usize).min(cores - 1);
                    let inside = angle - sector as f32 * sector_angle;
                    // Distance to the nearest side of the sector, negative in
                    // the gap.
                    let to_side = inside.min(sector_angle - inside).min(PI / 2.0);
                    let side = r * to_side.sin() - SECTOR_GAP / 2.0;
                    if r > SPEED.0 - 1.0 {
                        let shape =
                            byte((r - SPEED.0 + 0.5).min(SPEED.1 - r + 0.5).min(side + 0.5));
                        if shape > 0 {
                            reactor.speeds.push(Speed {
                                at,
                                sector: sector as u8,
                                along: byte(inside / sector_angle),
                                shape,
                            });
                        }
                        continue;
                    }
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
        let r = SPEED.1 + 2.0;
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
        for p in &self.speeds {
            let s = sectors.get(usize::from(p.sector));
            let on = s.is_some_and(|s| f64::from(p.along) / 255.0 <= s.speed);
            let big = s.is_some_and(|s| s.big);
            let colour = match (on, big) {
                (false, _) => TRACK_LOW,
                (true, false) => LITTLE_HIGH,
                (true, true) => BIG_HIGH,
            };
            data[p.at as usize] = opaque(mix(BG, colour, u32::from(p.shape)));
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

/// A rounded tile filled up to `level` with a liquid whose surface moves.
pub fn liquid(c: &mut Canvas, rect: Rect, radius: f32, level: f64, colour: Rgb, time: f64) {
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
            let mut rgb = CARD;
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
                rgb = mix(BG, rgb, u32::from(shape));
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
        liquid(&mut c, Rect::new(10.0, 10.0, 90.0, 50.0), 8.0, 0.5, OK, 1.0);
        assert_eq!(pixel(&c, 10, 10), BG);
        assert_eq!(pixel(&c, 50, 13), CARD);
        assert_ne!(pixel(&c, 50, 45), CARD);
    }
}
