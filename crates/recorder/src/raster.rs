//! [`CellFrame`] → pixels, mimicking a terminal: each cell is an integer `cw x ch` box.
//! Half-block and braille cells are drawn geometrically (no font); other glyphs use the
//! embedded monospace font.

use crate::font::Font;
use crate::image::RgbImage;
use engine::encode::CellFrame;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellSize {
    pub w: usize,
    pub h: usize,
}

impl CellSize {
    /// 12x24 px: 90x80 cells fill 1080x1920 exactly (9:16 portrait).
    pub const VIDEO: CellSize = CellSize { w: 12, h: 24 };
    /// Compact preview cells for sheets.
    pub const PREVIEW: CellSize = CellSize { w: 6, h: 12 };
    /// Exact sub-pixel grid (golden tests): braille dots and half blocks map to 1 px each.
    pub const EXACT: CellSize = CellSize { w: 2, h: 4 };

    pub fn parse(s: &str) -> Option<CellSize> {
        let (a, b) = s.split_once('x')?;
        Some(CellSize {
            w: a.trim().parse().ok()?,
            h: b.trim().parse().ok()?,
        })
    }
}

/// Braille dot bit for sub-cell (dx 0..2, dy 0..4).
const BITS: [[u32; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];

pub fn raster(frame: &CellFrame, cs: CellSize, font: &Font) -> RgbImage {
    let mut img = RgbImage::new(
        frame.cols as usize * cs.w,
        frame.rows as usize * cs.h,
        [0; 3],
    );
    raster_into(frame, cs, font, &mut img);
    img
}

pub fn raster_into(frame: &CellFrame, cs: CellSize, font: &Font, img: &mut RgbImage) {
    let (w, h) = (frame.cols as usize * cs.w, frame.rows as usize * cs.h);
    if img.w != w || img.h != h {
        *img = RgbImage::new(w, h, [0; 3]);
    }
    let font_px = cs.h as f32 * 0.82;
    let ascent = font.ascent(font_px);
    for row in 0..frame.rows {
        for col in 0..frame.cols {
            let c = frame.at(col, row);
            let (x0, y0) = (col as usize * cs.w, row as usize * cs.h);
            img.fill_rect(x0, y0, cs.w, cs.h, c.bg);
            match c.ch {
                ' ' => {}
                '▀' => img.fill_rect(x0, y0, cs.w, cs.h / 2, c.fg),
                '▄' => img.fill_rect(x0, y0 + cs.h / 2, cs.w, cs.h - cs.h / 2, c.fg),
                '█' => img.fill_rect(x0, y0, cs.w, cs.h, c.fg),
                ch if ('\u{2800}'..='\u{28ff}').contains(&ch) => {
                    let bits = ch as u32 - 0x2800;
                    draw_braille(img, x0, y0, cs, bits, c.fg);
                }
                ch => {
                    let adv = font.advance(font_px);
                    let x = x0 as f32 + (cs.w as f32 - adv) / 2.0;
                    let base = y0 as f32 + (cs.h as f32 - font_px) / 2.0 + ascent;
                    font.draw_char(img, ch, x, base, font_px, c.fg, 1.0);
                }
            }
        }
    }
}

fn draw_braille(img: &mut RgbImage, x0: usize, y0: usize, cs: CellSize, bits: u32, fg: [u8; 3]) {
    let (sw, sh) = (cs.w as f32 / 2.0, cs.h as f32 / 4.0);
    let exact = cs.w <= 4;
    for dx in 0..2 {
        for dy in 0..4 {
            if bits & BITS[dx][dy] == 0 {
                continue;
            }
            if exact {
                let (ax, ay) = (
                    x0 + (dx as f32 * sw) as usize,
                    y0 + (dy as f32 * sh) as usize,
                );
                img.fill_rect(ax, ay, sw.ceil() as usize, sh.ceil() as usize, fg);
                continue;
            }
            // Round dot like a terminal font: diameter ≈ 70 % of the sub-cell width.
            let (cx, cy) = (
                x0 as f32 + (dx as f32 + 0.5) * sw,
                y0 as f32 + (dy as f32 + 0.5) * sh,
            );
            let r = sw.min(sh) * 0.36;
            let (ix0, iy0) = (
                (cx - r - 1.0).floor() as usize,
                (cy - r - 1.0).floor() as usize,
            );
            let (ix1, iy1) = (
                (cx + r + 1.0).ceil() as usize,
                (cy + r + 1.0).ceil() as usize,
            );
            for y in iy0..iy1 {
                for x in ix0..ix1 {
                    let (px, py) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                    let d = (px * px + py * py).sqrt();
                    let cov = (r + 0.5 - d).clamp(0.0, 1.0);
                    img.blend(x, y, fg, cov);
                }
            }
        }
    }
}
