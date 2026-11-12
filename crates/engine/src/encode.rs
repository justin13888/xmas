//! Canvas → [`CellFrame`]: the single shared path to terminal *and* PNG/video.

use crate::canvas::{Canvas, Px};
use crate::color::{Rgb, linear_to_srgb, luma_srgb8};

/// How sub-pixels map onto terminal cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// `▀` with fg = top, bg = bottom: 1x2 square sub-pixels per cell. Best for gradients.
    Half,
    /// Braille 2x4 dots per cell, two colours per cell. Best for fine points and lines.
    Braille,
    /// Plain ASCII ramp, 1x2 samples per cell, single bg colour.
    Ascii,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Half, Mode::Braille, Mode::Ascii];

    /// Sub-pixels per cell (x, y).
    pub fn cell_px(self) -> (usize, usize) {
        match self {
            Mode::Half | Mode::Ascii => (1, 2),
            Mode::Braille => (2, 4),
        }
    }

    /// Canvas size for a terminal of `cols` x `rows`.
    pub fn canvas_size(self, cols: u16, rows: u16) -> (usize, usize) {
        let (cx, cy) = self.cell_px();
        (cols as usize * cx, rows as usize * cy)
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Half => "half",
            Mode::Braille => "braille",
            Mode::Ascii => "ascii",
        }
    }

    pub fn parse(s: &str) -> Option<Mode> {
        match s {
            "half" => Some(Mode::Half),
            "braille" => Some(Mode::Braille),
            "ascii" => Some(Mode::Ascii),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorDepth {
    TrueColor,
    /// xterm 256-colour cube + grey ramp (indices 16..=255; the themeable 0..15 are avoided).
    Ansi256,
}

impl ColorDepth {
    /// `COLORTERM=truecolor|24bit` ⇒ truecolor, else 256.
    pub fn detect_from(colorterm: Option<&str>) -> ColorDepth {
        match colorterm {
            Some(v) if v.contains("truecolor") || v.contains("24bit") => ColorDepth::TrueColor,
            _ => ColorDepth::Ansi256,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EncodeOpts {
    pub mode: Mode,
    pub depth: ColorDepth,
    /// Ordered dithering when quantizing to 256 colours.
    pub dither256: bool,
    /// Background used by ASCII mode (piece palette[0]).
    pub bg: Rgb,
}

impl EncodeOpts {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            depth: ColorDepth::TrueColor,
            dither256: false,
            bg: Rgb::BLACK,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cell {
    pub ch: char,
    pub fg: [u8; 3],
    pub bg: [u8; 3],
}

impl Cell {
    pub const BLANK: Cell = Cell {
        ch: ' ',
        fg: [0; 3],
        bg: [0; 3],
    };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellFrame {
    pub cols: u16,
    pub rows: u16,
    pub mode: Mode,
    pub cells: Vec<Cell>,
}

impl CellFrame {
    pub fn new(cols: u16, rows: u16, mode: Mode) -> Self {
        Self {
            cols,
            rows,
            mode,
            cells: vec![Cell::BLANK; cols as usize * rows as usize],
        }
    }
    #[inline]
    pub fn at(&self, x: u16, y: u16) -> &Cell {
        &self.cells[y as usize * self.cols as usize + x as usize]
    }
    #[inline]
    pub fn at_mut(&mut self, x: u16, y: u16) -> &mut Cell {
        &mut self.cells[y as usize * self.cols as usize + x as usize]
    }

    /// Stable 64-bit FNV-1a hash of the frame (golden tests, determinism checks).
    pub fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |b: u8| {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        };
        for b in self
            .cols
            .to_le_bytes()
            .into_iter()
            .chain(self.rows.to_le_bytes())
        {
            eat(b);
        }
        for c in &self.cells {
            for b in (c.ch as u32).to_le_bytes() {
                eat(b);
            }
            c.fg.iter().chain(&c.bg).for_each(|&b| eat(b));
        }
        h
    }

    /// Write `text` into the frame (status lines, friendly messages). Clipped.
    pub fn put_str(&mut self, x: u16, y: u16, text: &str, fg: [u8; 3], bg: [u8; 3]) {
        if y >= self.rows {
            return;
        }
        for (i, ch) in text.chars().enumerate() {
            let xx = x as usize + i;
            if xx >= self.cols as usize {
                break;
            }
            *self.at_mut(xx as u16, y) = Cell { ch, fg, bg };
        }
    }
}

/// Interleaved gradient noise (Jimenez 2014) in [0, 1): a cheap static blue-ish dither.
#[inline]
fn ign(x: usize, y: usize) -> f32 {
    let f = 0.067_110_56 * x as f32 + 0.005_837_15 * y as f32;
    let g = 52.982_918 * (f - f.floor());
    g - g.floor()
}

const BAYER4: [[f32; 4]; 4] = [
    [0.0, 8.0, 2.0, 10.0],
    [12.0, 4.0, 14.0, 6.0],
    [3.0, 11.0, 1.0, 9.0],
    [15.0, 7.0, 13.0, 5.0],
];

/// Linear premultiplied pixel (composited over black) → dithered sRGB8.
#[inline]
fn to8(p: Px, x: usize, y: usize) -> [u8; 3] {
    let d = ign(x, y) - 0.5; // ±0.5 LSB
    let q = |v: f32| {
        if v >= 1.0 {
            255
        } else if v <= 0.0 {
            0
        } else {
            (linear_to_srgb(v) * 255.0 + 0.5 + d).clamp(0.0, 255.0) as u8
        }
    };
    [q(p.r), q(p.g), q(p.b)]
}

const CUBE: [u8; 6] = [0, 95, 135, 175, 215, 255];

/// Index (16..=255) of the nearest xterm-256 colour.
pub fn nearest_256(c: [u8; 3]) -> u8 {
    let cube_idx = |v: u8| -> usize {
        // Nearest of CUBE levels.
        let mut best = 0;
        for (i, &l) in CUBE.iter().enumerate() {
            if (l as i32 - v as i32).abs() < (CUBE[best] as i32 - v as i32).abs() {
                best = i;
            }
        }
        best
    };
    let (ri, gi, bi) = (cube_idx(c[0]), cube_idx(c[1]), cube_idx(c[2]));
    let cube = [CUBE[ri], CUBE[gi], CUBE[bi]];
    let avg = (c[0] as u32 + c[1] as u32 + c[2] as u32) / 3;
    let gi_ = (((avg as i32 - 8).max(0) + 5) / 10).min(23) as u8;
    let gv = 8 + 10 * gi_;
    let dist = |a: [u8; 3]| -> i32 {
        let dr = a[0] as i32 - c[0] as i32;
        let dg = a[1] as i32 - c[1] as i32;
        let db = a[2] as i32 - c[2] as i32;
        2 * dr * dr + 4 * dg * dg + 3 * db * db
    };
    if dist([gv, gv, gv]) < dist(cube) {
        232 + gi_
    } else {
        16 + 36 * ri as u8 + 6 * gi as u8 + bi as u8
    }
}

/// sRGB value of an xterm-256 index (16..=255).
pub fn rgb_of_256(i: u8) -> [u8; 3] {
    if i >= 232 {
        let v = 8 + 10 * (i - 232);
        [v, v, v]
    } else {
        let i = i.saturating_sub(16);
        [
            CUBE[(i / 36) as usize],
            CUBE[((i / 6) % 6) as usize],
            CUBE[(i % 6) as usize],
        ]
    }
}

#[inline]
fn quantize(c: [u8; 3], opts: &EncodeOpts, x: usize, y: usize) -> [u8; 3] {
    match opts.depth {
        ColorDepth::TrueColor => c,
        ColorDepth::Ansi256 => {
            let c = if opts.dither256 {
                let t = (BAYER4[y & 3][x & 3] + 0.5) / 16.0 - 0.5;
                let k = t * 40.0; // ~ one cube step
                let f = |v: u8| (v as f32 + k).clamp(0.0, 255.0) as u8;
                [f(c[0]), f(c[1]), f(c[2])]
            } else {
                c
            };
            rgb_of_256(nearest_256(c))
        }
    }
}

fn mean3(cs: &[[u8; 3]]) -> [u8; 3] {
    let n = cs.len().max(1) as u32;
    let mut s = [0u32; 3];
    for c in cs {
        for k in 0..3 {
            s[k] += c[k] as u32;
        }
    }
    [(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8]
}

/// Braille dot bit for sub-cell (dx 0..2, dy 0..4).
const BRAILLE_BITS: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];

/// ASCII ramp, sparse to dense. Coverage estimates are used to normalize ink colour.
const RAMP: &[(char, f32)] = &[
    ('.', 0.10),
    (':', 0.18),
    ('-', 0.22),
    ('=', 0.32),
    ('+', 0.36),
    ('*', 0.42),
    ('#', 0.55),
    ('%', 0.62),
    ('@', 0.75),
];

/// Encode a canvas into a cell frame. `out` is resized as needed and reused.
pub fn encode(canvas: &Canvas, opts: &EncodeOpts, out: &mut CellFrame) {
    let (cx, cy) = opts.mode.cell_px();
    let cols = (canvas.w() / cx) as u16;
    let rows = (canvas.h() / cy) as u16;
    if out.cols != cols || out.rows != rows || out.mode != opts.mode {
        *out = CellFrame::new(cols, rows, opts.mode);
    }
    let px8 = |x: usize, y: usize| to8(canvas.get(x as i32, y as i32), x, y);
    match opts.mode {
        Mode::Half => {
            for row in 0..rows as usize {
                for col in 0..cols as usize {
                    let top = quantize(px8(col, row * 2), opts, col, row * 2);
                    let bot = quantize(px8(col, row * 2 + 1), opts, col, row * 2 + 1);
                    let cell = out.at_mut(col as u16, row as u16);
                    *cell = if top == bot {
                        Cell {
                            ch: ' ',
                            fg: top,
                            bg: bot,
                        }
                    } else {
                        Cell {
                            ch: '▀',
                            fg: top,
                            bg: bot,
                        }
                    };
                }
            }
        }
        Mode::Braille => {
            let mut dots = [[0u8; 3]; 8];
            let mut lum = [0f32; 8];
            for row in 0..rows as usize {
                for col in 0..cols as usize {
                    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                    for dy in 0..4 {
                        for dx in 0..2 {
                            let i = dy * 2 + dx;
                            dots[i] = px8(col * 2 + dx, row * 4 + dy);
                            lum[i] = luma_srgb8(dots[i]);
                            lo = lo.min(lum[i]);
                            hi = hi.max(lum[i]);
                        }
                    }
                    let cell = out.at_mut(col as u16, row as u16);
                    if hi - lo < 0.035 {
                        let m = quantize(mean3(&dots), opts, col, row);
                        *cell = Cell {
                            ch: ' ',
                            fg: m,
                            bg: m,
                        };
                        continue;
                    }
                    let mid = (lo + hi) * 0.5;
                    let mut bits = 0u8;
                    let mut fgs = Vec::with_capacity(8);
                    let mut bgs = Vec::with_capacity(8);
                    for dy in 0..4 {
                        for dx in 0..2 {
                            let i = dy * 2 + dx;
                            if lum[i] > mid {
                                bits |= BRAILLE_BITS[dx][dy];
                                fgs.push(dots[i]);
                            } else {
                                bgs.push(dots[i]);
                            }
                        }
                    }
                    *cell = Cell {
                        ch: char::from_u32(0x2800 + bits as u32).unwrap_or(' '),
                        fg: quantize(mean3(&fgs), opts, col, row),
                        bg: quantize(mean3(&bgs), opts, col, row),
                    };
                }
            }
        }
        Mode::Ascii => {
            let bg8 = quantize(opts.bg.to_srgb8(), opts, 0, 0);
            let bgl = luma_srgb8(bg8);
            for row in 0..rows as usize {
                for col in 0..cols as usize {
                    let pt = canvas.get(col as i32, (row * 2) as i32).rgb();
                    let pb = canvas.get(col as i32, (row * 2 + 1) as i32).rgb();
                    let avg = (pt + pb) * 0.5;
                    let a8 = to8(crate::canvas::Px::opaque(avg), col, row);
                    let v = (luma_srgb8(a8) - bgl).max(0.0) / (1.0 - bgl).max(0.05);
                    let cell = out.at_mut(col as u16, row as u16);
                    if v < 0.035 {
                        *cell = Cell {
                            ch: ' ',
                            fg: bg8,
                            bg: bg8,
                        };
                        continue;
                    }
                    let (lt, lb) = (pt.luminance(), pb.luminance());
                    let (ch, cov) = if v < 0.12 && lt > 2.5 * lb {
                        ('\'', 0.08)
                    } else if v < 0.12 && lb > 2.5 * lt {
                        ('.', 0.10)
                    } else {
                        let i = ((v.sqrt() * RAMP.len() as f32) as usize).min(RAMP.len() - 1);
                        RAMP[i]
                    };
                    // Ink colour: what the glyph must emit so that coverage × ink ≈ the real light.
                    let ink = (avg - opts.bg * (1.0 - cov)) * (1.0 / cov);
                    let m = ink.max_channel();
                    let ink = if m > 1.0 { ink * (1.0 / m) } else { ink };
                    *cell = Cell {
                        ch,
                        fg: quantize(ink.to_srgb8(), opts, col, row),
                        bg: bg8,
                    };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_block_basic() {
        let mut c = Canvas::new(2, 2);
        c.clear(Rgb::BLACK);
        c.over(0, 0, Rgb::WHITE, 1.0);
        let mut f = CellFrame::new(0, 0, Mode::Half);
        encode(&c, &EncodeOpts::new(Mode::Half), &mut f);
        assert_eq!((f.cols, f.rows), (2, 1));
        assert_eq!(f.at(0, 0).ch, '▀');
        assert_eq!(f.at(0, 0).fg, [255, 255, 255]);
        assert_eq!(f.at(1, 0).ch, ' ');
    }

    #[test]
    fn braille_single_dot() {
        let mut c = Canvas::new(2, 4);
        c.clear(Rgb::BLACK);
        c.over(1, 3, Rgb::WHITE, 1.0);
        let mut f = CellFrame::new(0, 0, Mode::Braille);
        encode(&c, &EncodeOpts::new(Mode::Braille), &mut f);
        assert_eq!(f.at(0, 0).ch, '\u{2880}');
    }

    #[test]
    fn xterm256_roundtrip() {
        for i in 16..=255u8 {
            assert_eq!(nearest_256(rgb_of_256(i)), i, "index {i}");
        }
    }
}
