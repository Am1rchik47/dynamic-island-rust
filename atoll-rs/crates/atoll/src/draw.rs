//! Drawing: a small canvas over `tiny-skia` and a text engine over `fontdue`.
//!
//! The island draws itself every frame: the rounded pill, the glow, the
//! characters and the text. Everything is rasterised on the CPU into a picture
//! that is handed to the window.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock};

use fontdue::Font;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Transform};

/// A colour with an alpha channel, 0 to 255.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

#[allow(dead_code)]
impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
        Rgba { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
        Rgba { r, g, b, a }
    }

    /// A colour written as `#rrggbb`.
    pub fn from_hex(text: &str) -> Rgba {
        let text = text.trim().trim_start_matches('#');
        let parse = |i: usize| -> u8 {
            u8::from_str_radix(text.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0)
        };
        if text.len() >= 6 {
            Rgba::rgb(parse(0), parse(2), parse(4))
        } else {
            Rgba::rgb(0, 0, 0)
        }
    }

    /// The colour with a new alpha.
    pub fn with_alpha(self, a: u8) -> Rgba {
        Rgba { a, ..self }
    }

    fn to_skia(self) -> Color {
        Color::from_rgba8(self.r, self.g, self.b, self.a)
    }
}

/// A rectangle.
#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// Whether a point is inside.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }
}

/// The picture the island draws into.\r
#[allow(dead_code)]
pub struct Canvas {
    pub pixmap: Pixmap,
}

// The primitives below are the drawing vocabulary of the island; not every
// one of them is used by the pages that exist today.
#[allow(dead_code)]
impl Canvas {
    /// A blank picture of the given size.
    pub fn new(width: u32, height: u32) -> Canvas {
        Canvas {
            pixmap: Pixmap::new(width.max(1), height.max(1)).expect("the picture is too big"),
        }
    }

    /// Clear everything.
    pub fn clear(&mut self) {
        self.pixmap.fill(Color::TRANSPARENT);
    }

    /// Fill a rectangle.
    pub fn fill_rect(&mut self, rect: Rect, color: Rgba) {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        let target = tiny_skia::Rect::from_xywh(rect.x, rect.y, rect.w, rect.h)
            .unwrap_or_else(|| tiny_skia::Rect::from_ltrb(rect.x, rect.y, rect.right(), rect.bottom()).unwrap_or(tiny_skia::Rect::from_ltrb(0.0, 0.0, 1.0, 1.0).unwrap()));
        self.pixmap.fill_rect(target, &paint, Transform::identity(), None);
    }

    /// Fill a rounded rectangle.
    pub fn fill_round_rect(&mut self, rect: Rect, radius: f32, color: Rgba) {
        let Some(path) = rounded_rect_path(rect, radius) else {
            return;
        };
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        self.pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    /// Fill a circle.
    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: Rgba) {
        let mut path = PathBuilder::new();
        path.push_circle(cx, cy, radius);
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        if let Some(path) = path.finish() {
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    /// Fill a shape given by its points.
    pub fn fill_polygon(&mut self, points: &[(f32, f32)], color: Rgba) {
        if points.len() < 3 {
            return;
        }
        let mut path = PathBuilder::new();
        path.move_to(points[0].0, points[0].1);
        for point in &points[1..] {
            path.line_to(point.0, point.1);
        }
        path.close();
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        if let Some(path) = path.finish() {
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    /// A soft shadow under the island.
    pub fn shadow(&mut self, rect: Rect, radius: f32, spread: f32, color: Rgba) {
        // A few rounded rectangles with a falling alpha look like a blur.
        let steps = 10;
        for step in 0..steps {
            let t = step as f32 / steps as f32;
            let grow = spread * (1.0 - t);
            let alpha = (color.a as f32 * (1.0 - t) / steps as f32) as u8;
            self.fill_round_rect(
                Rect::new(
                    rect.x - grow,
                    rect.y - grow,
                    rect.w + grow * 2.0,
                    rect.h + grow * 2.0,
                ),
                radius + grow,
                color.with_alpha(alpha),
            );
        }
    }

    /// Draw a piece of text and return how wide it was.
    ///
    /// `y` is the top of the line of text.
    pub fn text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Rgba,
        weight: FontWeight,
    ) -> f32 {
        self.text_at(text, x, y, size, color, weight)
    }

    /// Draw a piece of text with its middle at `x`.
    pub fn text_centered(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Rgba,
        weight: FontWeight,
    ) -> f32 {
        let width = self.measure(text, size, weight);
        self.text_at(text, x - width / 2.0, y, size, color, weight)
    }

    /// Draw a piece of text with its left side at `x`.
    pub fn text_at(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Rgba,
        weight: FontWeight,
    ) -> f32 {
        // The fonts are loaded once for the whole run. They used to be read and
        // parsed again for every frame, which cost more than the drawing
        // itself and made the island lag behind the mouse.
        let mut fonts = fonts();
        let glyphs = fonts.shape(text, size, weight);
        let baseline = y + fonts.ascent(size, weight);
        let width = fonts.measure(text, size, weight);
        drop(fonts);
        for glyph in glyphs {
            self.blit(&glyph, x, baseline, color);
        }
        width
    }

    /// How wide a piece of text is.
    pub fn measure(&self, text: &str, size: f32, weight: FontWeight) -> f32 {
        fonts().measure(text, size, weight)
    }

    /// How tall a piece of text is.
    pub fn line_height(&self, size: f32, weight: FontWeight) -> f32 {
        fonts().line_height(size, weight)
    }

    /// Put one glyph into the picture.
    fn blit(&mut self, glyph: &ShapedGlyph, origin_x: f32, baseline: f32, color: Rgba) {
        if glyph.width == 0 || glyph.height == 0 {
            return;
        }
        let x0 = (origin_x + glyph.x + glyph.xmin as f32).floor() as i32;
        let y0 = (baseline + glyph.ymin as f32).floor() as i32;
        let picture_width = self.pixmap.width();
        let picture_height = self.pixmap.height();
        let data = self.pixmap.data_mut();
        let stride = picture_width as usize * 4;
        for row in 0..glyph.height {
            let target_y = y0 + row as i32;
            if target_y < 0 || target_y as u32 >= picture_height {
                continue;
            }
            for col in 0..glyph.width {
                let target_x = x0 + col as i32;
                if target_x < 0 || target_x as u32 >= picture_width {
                    continue;
                }
                let coverage = glyph.coverage[row * glyph.width + col] as u32;
                if coverage == 0 {
                    continue;
                }
                // The glyph is a mask: every pixel has the same colour, the
                // mask only says how much of it is there.
                let src_alpha = coverage * color.a as u32 / 255;
                if src_alpha == 0 {
                    continue;
                }
                let offset = target_y as usize * stride + target_x as usize * 4;
                let dst_alpha = data[offset + 3] as u32;
                // The picture keeps premultiplied values.
                let out_alpha = src_alpha + dst_alpha * (255 - src_alpha) / 255;
                if out_alpha == 0 {
                    data[offset] = 0;
                    data[offset + 1] = 0;
                    data[offset + 2] = 0;
                    data[offset + 3] = 0;
                    continue;
                }
                for (channel, source) in [color.r, color.g, color.b].into_iter().enumerate() {
                    let src = source as u32 * src_alpha / 255;
                    let dst =
                        data[offset + channel] as u32 * dst_alpha * (255 - src_alpha) / 255 / 255;
                    data[offset + channel] = ((src + dst).min(255)) as u8;
                }
                data[offset + 3] = out_alpha.min(255) as u8;
            }
        }
    }

    /// The picture as BGRA bytes, ready for the window.
    pub fn to_bgra(&self) -> Vec<u8> {
        let data = self.pixmap.data();
        let mut out = vec![0u8; data.len()];
        for (i, chunk) in data.chunks_exact(4).enumerate() {
            out[i * 4] = chunk[2];
            out[i * 4 + 1] = chunk[1];
            out[i * 4 + 2] = chunk[0];
            out[i * 4 + 3] = chunk[3];
        }
        out
    }
}

/// A rounded rectangle as a path.
fn rounded_rect_path(rect: Rect, radius: f32) -> Option<tiny_skia::Path> {
    let r = radius.min(rect.w / 2.0).min(rect.h / 2.0).max(0.0);
    let x = rect.x;
    let y = rect.y;
    let w = rect.w;
    let h = rect.h;
    let mut path = PathBuilder::new();
    path.move_to(x + r, y);
    path.line_to(x + w - r, y);
    path.quad_to(x + w, y, x + w, y + r);
    path.line_to(x + w, y + h - r);
    path.quad_to(x + w, y + h, x + w - r, y + h);
    path.line_to(x + r, y + h);
    path.quad_to(x, y + h, x, y + h - r);
    path.line_to(x, y + r);
    path.quad_to(x, y, x + r, y);
    path.close();
    path.finish()
}

/// Which weight of the system font to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontWeight {
    Regular,
    Bold,
}

/// A glyph that is ready to be drawn.
#[derive(Clone)]
struct ShapedGlyph {
    /// Where the glyph starts, relative to the pen.
    x: f32,
    /// The offset of the bitmap from the pen.
    xmin: i32,
    /// The offset of the bitmap from the baseline.
    ymin: i32,
    width: usize,
    height: usize,
    coverage: Vec<u8>,
}

/// The system fonts, loaded once for the whole process.
struct Fonts {
    faces: Vec<Font>,
    /// Which face belongs to which weight.
    regular: usize,
    bold: usize,
    /// A cache of the shaped strings.
    cache: HashMap<(String, u32, FontWeight), Vec<ShapedGlyph>>,
}

/// The fonts, read from the disk the first time text is drawn.
static FONTS: OnceLock<Mutex<Fonts>> = OnceLock::new();

/// The fonts of the process.
fn fonts() -> MutexGuard<'static, Fonts> {
    let fonts = FONTS.get_or_init(|| Mutex::new(Fonts::new()));
    fonts.lock().unwrap_or_else(|e| e.into_inner())
}

#[allow(dead_code)]
impl Fonts {
    /// Load the system font.
    fn new() -> Fonts {
        let mut fonts = Fonts {
            faces: Vec::new(),
            regular: 0,
            bold: 0,
            cache: HashMap::new(),
        };
        fonts.load_face("segoeui.ttf", false);
        fonts.load_face("segoeuib.ttf", true);
        fonts.load_face("arial.ttf", false);
        fonts.load_face("arialbd.ttf", true);
        fonts.load_face("tahoma.ttf", false);
        fonts.load_face("tahomabd.ttf", true);
        if fonts.faces.is_empty() {
            // A font that is always there.
            if let Ok(bytes) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
                if let Ok(font) = Font::from_bytes(bytes, fontdue::FontSettings::default()) {
                    fonts.faces.push(font);
                }
            }
        }
        fonts.regular = 0;
        fonts.bold = if fonts.faces.len() > 1 { 1 } else { 0 };
        fonts
    }

    /// Add a font file if it can be read.
    fn load_face(&mut self, name: &str, bold: bool) {
        let path = format!("C:\\Windows\\Fonts\\{name}");
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        let Ok(font) = Font::from_bytes(bytes, fontdue::FontSettings::default()) else {
            return;
        };
        self.faces.push(font);
        if bold {
            self.bold = self.faces.len() - 1;
        } else if self.regular == 0 {
            self.regular = self.faces.len() - 1;
        }
    }

    fn face(&self, weight: FontWeight) -> usize {
        match weight {
            FontWeight::Regular => self.regular,
            FontWeight::Bold => self.bold,
        }
    }

    /// Break a string into glyphs.
    fn shape(&mut self, text: &str, size: f32, weight: FontWeight) -> Vec<ShapedGlyph> {
        let key = (text.to_string(), size as u32, weight);
        if let Some(cached) = self.cache.get(&key) {
            return cached.clone();
        }
        let face = self.face(weight);
        let font = &self.faces[face];
        let mut glyphs = Vec::new();
        let mut pen = 0.0f32;
        for character in text.chars() {
            let (metrics, coverage) = font.rasterize(character, size);
            glyphs.push(ShapedGlyph {
                x: pen,
                xmin: metrics.xmin,
                ymin: metrics.ymin,
                width: metrics.width,
                height: metrics.height,
                coverage,
            });
            pen += metrics.advance_width;
        }
        // Only the last few strings are kept, so a long session does not grow
        // without end. The limit is well above what a whole screen of text
        // needs, because emptying the cache means every glyph is rasterised
        // again on the next frame.
        if self.cache.len() > 1024 {
            self.cache.clear();
        }
        self.cache.insert(key, glyphs.clone());
        glyphs
    }

    /// How wide a string is.
    fn measure(&self, text: &str, size: f32, weight: FontWeight) -> f32 {
        let font = &self.faces[self.face(weight)];
        text.chars()
            .map(|c| font.rasterize(c, size).0.advance_width)
            .sum()
    }

    /// How far the letters reach above the baseline.
    fn ascent(&self, size: f32, weight: FontWeight) -> f32 {
        let font = &self.faces[self.face(weight)];
        // The letter H stands for the height of the capitals.
        let metrics = font.rasterize('H', size).0;
        (-metrics.ymin as f32).max(size * 0.6)
    }

    /// How tall a line of text is.
    fn line_height(&self, size: f32, weight: FontWeight) -> f32 {
        let font = &self.faces[self.face(weight)];
        let ascent = (-font.rasterize('H', size).0.ymin as f32).max(size * 0.6);
        let descent = font.rasterize('g', size).0.ymin as f32;
        ascent + descent.max(size * 0.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_read_from_hex() {
        let c = Rgba::from_hex("#ff8800");
        assert_eq!((c.r, c.g, c.b, c.a), (255, 136, 0, 255));
    }

    #[test]
    fn the_canvas_paints_pixels() {
        let mut canvas = Canvas::new(10, 10);
        canvas.fill_rect(Rect::new(0.0, 0.0, 10.0, 10.0), Rgba::rgb(255, 0, 0));
        let data = canvas.pixmap.data();
        assert_eq!(&data[0..4], &[255, 0, 0, 255]);
    }

    #[test]
    fn text_has_a_width() {
        let canvas = Canvas::new(10, 10);
        let width = canvas.measure("Hello", 20.0, FontWeight::Regular);
        assert!(width > 10.0, "the text should be wider than nothing");
    }
}
