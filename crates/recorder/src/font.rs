//! Embedded JetBrains Mono (SIL OFL 1.1, see `assets/fonts/OFL.txt`) via fontdue,
//! with a glyph cache. Used for ASCII-mode cells, labels and title overlays.

use crate::image::RgbImage;
use std::cell::RefCell;
use std::collections::HashMap;

static FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");

struct Glyph {
    w: usize,
    h: usize,
    xmin: i32,
    ymin: i32,
    advance: f32,
    cov: Vec<u8>,
}

pub struct Font {
    font: fontdue::Font,
    cache: RefCell<HashMap<(char, u32), Glyph>>,
}

impl Default for Font {
    fn default() -> Self {
        Self::new()
    }
}

impl Font {
    pub fn new() -> Self {
        let font = fontdue::Font::from_bytes(FONT_BYTES, fontdue::FontSettings::default())
            .expect("embedded font is valid");
        Self {
            font,
            cache: RefCell::new(HashMap::new()),
        }
    }

    fn with_glyph<R>(&self, ch: char, px: f32, f: impl FnOnce(&Glyph) -> R) -> R {
        let key = (ch, (px * 4.0) as u32);
        let mut cache = self.cache.borrow_mut();
        let g = cache.entry(key).or_insert_with(|| {
            let (m, cov) = self.font.rasterize(ch, px);
            Glyph {
                w: m.width,
                h: m.height,
                xmin: m.xmin,
                ymin: m.ymin,
                advance: m.advance_width,
                cov,
            }
        });
        f(g)
    }

    /// Ascent for a pixel size (baseline offset from the top of a line box).
    pub fn ascent(&self, px: f32) -> f32 {
        self.font
            .horizontal_line_metrics(px)
            .map_or(px * 0.8, |m| m.ascent)
    }

    pub fn advance(&self, px: f32) -> f32 {
        self.with_glyph('M', px, |g| g.advance)
    }

    /// Draw one glyph with its baseline at `(x, baseline)`; returns the advance.
    pub fn draw_char(
        &self,
        img: &mut RgbImage,
        ch: char,
        x: f32,
        baseline: f32,
        px: f32,
        color: [u8; 3],
        alpha: f32,
    ) -> f32 {
        self.with_glyph(ch, px, |g| {
            let ox = (x + g.xmin as f32).round() as i64;
            let oy = (baseline - g.ymin as f32 - g.h as f32).round() as i64;
            for gy in 0..g.h {
                for gx in 0..g.w {
                    let c = g.cov[gy * g.w + gx];
                    if c == 0 {
                        continue;
                    }
                    let (px_, py_) = (ox + gx as i64, oy + gy as i64);
                    if px_ >= 0 && py_ >= 0 {
                        img.blend(px_ as usize, py_ as usize, color, c as f32 / 255.0 * alpha);
                    }
                }
            }
            g.advance
        })
    }

    /// Width in pixels of `text` at size `px` (monospace).
    pub fn text_width(&self, text: &str, px: f32) -> f32 {
        text.chars().count() as f32 * self.advance(px)
    }

    /// Draw a line of text with its top-left at `(x, y)`.
    pub fn draw_text(
        &self,
        img: &mut RgbImage,
        text: &str,
        x: f32,
        y: f32,
        px: f32,
        color: [u8; 3],
        alpha: f32,
    ) {
        let base = y + self.ascent(px);
        let mut cx = x;
        for ch in text.chars() {
            cx += self.draw_char(img, ch, cx, base, px, color, alpha);
        }
    }

    /// Letter-spaced text, centred on `cx`. Used for title overlays.
    pub fn draw_text_centered(
        &self,
        img: &mut RgbImage,
        text: &str,
        cx: f32,
        y: f32,
        px: f32,
        tracking: f32,
        color: [u8; 3],
        alpha: f32,
    ) {
        let n = text.chars().count() as f32;
        let w = n * (self.advance(px) + tracking) - tracking;
        let base = y + self.ascent(px);
        let mut x = cx - w / 2.0;
        for ch in text.chars() {
            x += self.draw_char(img, ch, x, base, px, color, alpha) + tracking;
        }
    }
}
