//! Drawing primitives: shapes with tiny-skia, text with cached glyphs.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use ab_glyph::{Font as _, FontVec, GlyphId, PxScale, ScaleFont as _, point};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path as SkPath, PathBuilder, Pixmap, Rect as SkRect,
    Stroke, Transform,
};

use crate::theme::Rgb;

/// Screen box, left, top, right, bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Rect {
    pub const fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self { x0, y0, x1, y1 }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        (self.x0..=self.x1).contains(&x) && (self.y0..=self.y1).contains(&y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    Huge,
    Clock,
    Big,
    Medium,
    Value,
    Text,
    Small,
    Mono,
    MonoBold,
}

impl Style {
    /// (index in `Fonts::faces`, em size in pixels).
    fn face(self) -> (usize, f32) {
        match self {
            Style::Huge => (1, 140.0),
            Style::Clock => (1, 104.0),
            Style::Medium => (1, 34.0),
            Style::Big => (1, 60.0),
            Style::Value => (1, 28.0),
            Style::Text => (0, 26.0),
            Style::Small => (0, 21.0),
            Style::Mono => (2, 21.0),
            Style::MonoBold => (3, 21.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// `x` is the left edge, `y` the ascender line.
    LeftTop,
    /// `x` is the right edge, `y` the ascender line.
    RightTop,
    /// Centred on both axes.
    Center,
}

struct Bitmap {
    left: i32,
    /// Offset from the baseline, usually negative.
    top: i32,
    width: usize,
    coverage: Vec<u8>,
}

pub struct Fonts {
    faces: [FontVec; 4],
    cache: HashMap<(Style, GlyphId), Option<Bitmap>>,
}

impl Fonts {
    pub const FILES: [&str; 4] = [
        "DejaVuSans.ttf",
        "DejaVuSans-Bold.ttf",
        "DejaVuSansMono.ttf",
        "DejaVuSansMono-Bold.ttf",
    ];

    pub fn load(directory: &Path) -> io::Result<Self> {
        let load = |name: &str| -> io::Result<FontVec> {
            let path = directory.join(name);
            let data = std::fs::read(&path)
                .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
            FontVec::try_from_vec(data)
                .map_err(|e| io::Error::other(format!("{}: {e}", path.display())))
        };
        let [a, b, c, d] = Self::FILES;
        Ok(Self {
            faces: [load(a)?, load(b)?, load(c)?, load(d)?],
            cache: HashMap::new(),
        })
    }

    /// The font, its ab_glyph scale and the pixels per font unit.
    fn scaled(&self, style: Style) -> (&FontVec, PxScale, f32) {
        let (index, size) = style.face();
        let font = &self.faces[index];
        let unit = size / font.units_per_em().unwrap_or(2048.0);
        // ab_glyph scales by the line height, not by the em square.
        (font, PxScale::from(font.height_unscaled() * unit), unit)
    }

    pub fn width(&self, style: Style, text: &str) -> f32 {
        self.advances(style, text)
            .last()
            .map_or(0.0, |(_, pen, advance)| pen + advance)
    }

    /// (glyph, pen position, advance) for each character.
    fn advances<'a>(
        &'a self,
        style: Style,
        text: &'a str,
    ) -> impl Iterator<Item = (GlyphId, f32, f32)> + 'a {
        let (font, scale, _) = self.scaled(style);
        let font = font.as_scaled(scale);
        let mut pen = 0.0;
        let mut previous = None;
        text.chars().map(move |c| {
            let id = font.glyph_id(c);
            if let Some(previous) = previous {
                pen += font.kern(previous, id);
            }
            previous = Some(id);
            let (position, advance) = (pen, font.h_advance(id));
            pen += advance;
            (id, position, advance)
        })
    }

    fn rasterize(&self, style: Style, id: GlyphId) -> Option<Bitmap> {
        let (font, scale, _) = self.scaled(style);
        let glyph = font.outline_glyph(id.with_scale_and_position(scale, point(0.0, 0.0)))?;
        let bounds = glyph.px_bounds();
        let (width, height) = (bounds.width() as usize, bounds.height() as usize);
        let mut coverage = vec![0; width * height];
        glyph.draw(|x, y, c| {
            if let Some(pixel) = coverage.get_mut(y as usize * width + x as usize) {
                *pixel = (c.clamp(0.0, 1.0) * 255.0) as u8;
            }
        });
        Some(Bitmap {
            left: bounds.min.x as i32,
            top: bounds.min.y as i32,
            width,
            coverage,
        })
    }
}

/// An opaque RGBA image, in the pixel order of the framebuffer.
#[derive(Clone)]
pub struct Canvas {
    pixmap: Pixmap,
}

fn color(rgb: Rgb) -> Color {
    Color::from_rgba8(rgb.0, rgb.1, rgb.2, 255)
}

fn paint(rgb: Rgb) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(color(rgb));
    paint.anti_alias = true;
    paint
}

/// `src` over `dst` with `alpha` out of 255.
fn blend(dst: &mut u8, src: u8, alpha: u32) {
    *dst = ((u32::from(src) * alpha + u32::from(*dst) * (255 - alpha) + 127) / 255) as u8;
}

/// Write `old` moved by `offset` pixels, with `new` following it, into `out`, a
/// buffer of the same size as both. A negative direction slides to the left.
pub fn compose_slide(out: &mut [u8], old: &Canvas, new: &Canvas, offset: u32, direction: i8) {
    let row = old.width() as usize * 4;
    let offset = offset.min(old.width()) as usize * 4;
    let rows = out.chunks_exact_mut(row);
    let pages = old
        .pixels()
        .chunks_exact(row)
        .zip(new.pixels().chunks_exact(row));
    for (out, (old, new)) in rows.zip(pages) {
        if direction < 0 {
            out[..row - offset].copy_from_slice(&old[offset..]);
            out[row - offset..].copy_from_slice(&new[..offset]);
        } else {
            out[offset..].copy_from_slice(&old[..row - offset]);
            out[..offset].copy_from_slice(&new[row - offset..]);
        }
    }
}

/// Copy only the boxes `rects` of `canvas` into `out`, a buffer of its size.
pub fn copy_rects(out: &mut [u8], canvas: &Canvas, rects: &[Rect]) {
    let row = canvas.width() as usize * 4;
    for rect in rects {
        let x0 = (rect.x0.max(0.0) as usize * 4).min(row);
        let x1 = (rect.x1.max(0.0).ceil() as usize * 4).clamp(x0, row);
        let rows = out
            .chunks_exact_mut(row)
            .zip(canvas.pixels().chunks_exact(row));
        let (y0, y1) = (rect.y0.max(0.0) as usize, rect.y1.max(0.0).ceil() as usize);
        for (out, pixels) in rows.take(y1).skip(y0) {
            out[x0..x1].copy_from_slice(&pixels[x0..x1]);
        }
    }
}

fn rounded_path(rect: Rect, radius: f32) -> Option<SkPath> {
    let Rect { x0, y0, x1, y1 } = rect;
    let r = radius.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    // Distance of the Bezier control points approximating a quarter circle.
    let k = r * (1.0 - 0.552_284_8);
    let mut path = PathBuilder::new();
    path.move_to(x0 + r, y0);
    path.line_to(x1 - r, y0);
    path.cubic_to(x1 - k, y0, x1, y0 + k, x1, y0 + r);
    path.line_to(x1, y1 - r);
    path.cubic_to(x1, y1 - k, x1 - k, y1, x1 - r, y1);
    path.line_to(x0 + r, y1);
    path.cubic_to(x0 + k, y1, x0, y1 - k, x0, y1 - r);
    path.line_to(x0, y0 + r);
    path.cubic_to(x0, y0 + k, x0 + k, y0, x0 + r, y0);
    path.close();
    path.finish()
}

impl Canvas {
    /// `None` for a zero or absurd size.
    pub fn new(width: u32, height: u32) -> Option<Self> {
        Pixmap::new(width, height).map(|pixmap| Self { pixmap })
    }

    pub fn width(&self) -> u32 {
        self.pixmap.width()
    }

    pub fn height(&self) -> u32 {
        self.pixmap.height()
    }

    pub fn pixels(&self) -> &[u8] {
        self.pixmap.data()
    }

    pub(crate) fn pixels_mut(&mut self) -> &mut [u8] {
        self.pixmap.data_mut()
    }

    pub fn png(&self) -> io::Result<Vec<u8>> {
        self.pixmap.encode_png().map_err(io::Error::other)
    }

    pub fn clear(&mut self, rgb: Rgb) {
        self.pixmap.fill(color(rgb));
    }

    /// Both canvases must have the same size.
    pub fn copy_from(&mut self, other: &Canvas) {
        self.pixmap.data_mut().copy_from_slice(other.pixels());
    }

    /// Cover the whole canvas with a translucent colour.
    pub fn fade(&mut self, rgb: Rgb, amount: f32) {
        let alpha = (amount.clamp(0.0, 1.0) * 255.0).round() as u32;
        for pixel in self.pixmap.data_mut().as_chunks_mut::<4>().0 {
            blend(&mut pixel[0], rgb.0, alpha);
            blend(&mut pixel[1], rgb.1, alpha);
            blend(&mut pixel[2], rgb.2, alpha);
        }
    }

    fn fill(&mut self, path: Option<SkPath>, rgb: Rgb) {
        if let Some(path) = path {
            self.pixmap.fill_path(
                &path,
                &paint(rgb),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    fn stroke(&mut self, path: Option<SkPath>, rgb: Rgb, width: f32, join: LineJoin) {
        if let Some(path) = path {
            let stroke = Stroke {
                width,
                line_join: join,
                line_cap: LineCap::Butt,
                ..Stroke::default()
            };
            self.pixmap
                .stroke_path(&path, &paint(rgb), &stroke, Transform::identity(), None);
        }
    }

    pub fn rect(&mut self, rect: Rect, rgb: Rgb) {
        if let Some(rect) = SkRect::from_ltrb(rect.x0, rect.y0, rect.x1, rect.y1) {
            self.pixmap
                .fill_rect(rect, &paint(rgb), Transform::identity(), None);
        }
    }

    pub fn rounded_rect(&mut self, rect: Rect, radius: f32, rgb: Rgb) {
        self.fill(rounded_path(rect, radius), rgb);
    }

    pub fn ellipse(&mut self, rect: Rect, rgb: Rgb) {
        let path =
            SkRect::from_ltrb(rect.x0, rect.y0, rect.x1, rect.y1).and_then(PathBuilder::from_oval);
        self.fill(path, rgb);
    }

    pub fn polyline(&mut self, points: &[(f32, f32)], rgb: Rgb, width: f32) {
        let mut path = PathBuilder::new();
        for (i, &(x, y)) in points.iter().enumerate() {
            if i == 0 {
                path.move_to(x, y);
            } else {
                path.line_to(x, y);
            }
        }
        self.stroke(path.finish(), rgb, width, LineJoin::Round);
    }

    /// Arc inside the circle of radius `r`; angles in degrees, clockwise from
    /// three o'clock.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, start: f32, end: f32, rgb: Rgb, width: f32) {
        let radius = r - width / 2.0;
        let points: Vec<(f32, f32)> = (0..=60)
            .map(|i| {
                let angle = (start + (end - start) * i as f32 / 60.0).to_radians();
                (cx + radius * angle.cos(), cy + radius * angle.sin())
            })
            .collect();
        self.polyline(&points, rgb, width);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        fonts: &mut Fonts,
        x: f32,
        y: f32,
        text: &str,
        style: Style,
        rgb: Rgb,
        anchor: Anchor,
    ) {
        let (font, _, unit) = fonts.scaled(style);
        let ascent = (font.ascent_unscaled() * unit).ceil();
        let descent = (-font.descent_unscaled() * unit).ceil();
        let (x, baseline) = match anchor {
            Anchor::LeftTop => (x, y + ascent),
            Anchor::RightTop => (x - fonts.width(style, text), y + ascent),
            Anchor::Center => (
                x - fonts.width(style, text) / 2.0,
                y + (ascent - descent) / 2.0,
            ),
        };
        let baseline = baseline.round() as i32;
        let glyphs: Vec<(GlyphId, i32)> = fonts
            .advances(style, text)
            .map(|(id, pen, _)| (id, (x + pen).round() as i32))
            .collect();
        for (id, pen) in glyphs {
            if !fonts.cache.contains_key(&(style, id)) {
                let bitmap = fonts.rasterize(style, id);
                fonts.cache.insert((style, id), bitmap);
            }
            if let Some(bitmap) = &fonts.cache[&(style, id)] {
                self.glyph(bitmap, pen + bitmap.left, baseline + bitmap.top, rgb);
            }
        }
    }

    fn glyph(&mut self, bitmap: &Bitmap, left: i32, top: i32, rgb: Rgb) {
        let (width, height) = (self.width() as i32, self.height() as i32);
        let data = self.pixmap.data_mut();
        for (row, coverage) in bitmap
            .coverage
            .chunks_exact(bitmap.width.max(1))
            .enumerate()
        {
            let y = top + row as i32;
            if y < 0 || y >= height {
                continue;
            }
            for (column, &alpha) in coverage.iter().enumerate() {
                let x = left + column as i32;
                if alpha == 0 || x < 0 || x >= width {
                    continue;
                }
                let at = (y * width + x) as usize * 4;
                let alpha = u32::from(alpha);
                blend(&mut data[at], rgb.0, alpha);
                blend(&mut data[at + 1], rgb.1, alpha);
                blend(&mut data[at + 2], rgb.2, alpha);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(canvas: &Canvas, x: u32, y: u32) -> u8 {
        canvas.pixels()[((y * canvas.width() + x) * 4) as usize]
    }

    #[test]
    fn slide_both_ways() {
        let mut old = Canvas::new(4, 1).unwrap();
        let mut new = old.clone();
        old.clear(Rgb(1, 1, 1));
        new.clear(Rgb(2, 2, 2));
        let mut out = vec![0; old.pixels().len()];
        compose_slide(&mut out, &old, &new, 1, -1);
        assert_eq!([0, 2, 3].map(|x| out[x * 4]), [1, 1, 2]);
        compose_slide(&mut out, &old, &new, 1, 1);
        assert_eq!([0, 1, 3].map(|x| out[x * 4]), [2, 1, 1]);
    }

    #[test]
    fn fade_blends() {
        let mut canvas = Canvas::new(1, 1).unwrap();
        canvas.clear(Rgb(200, 0, 0));
        canvas.fade(Rgb(100, 0, 0), 0.5);
        assert_eq!(pixel(&canvas, 0, 0), 150);
    }
}
