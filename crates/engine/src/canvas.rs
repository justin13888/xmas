//! The logical framebuffer: square sub-pixels holding **premultiplied linear RGBA** f32.
//!
//! Sub-pixel resolution depends on the output mode (see [`crate::encode::Mode`]):
//! half-block = 1x2 per cell, braille = 2x4 per cell, ascii = 1x2 per cell.
//! Pieces should size things relative to `w()`/`h()` and never assume a mode.

use crate::color::Rgb;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Px {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Px {
    pub const CLEAR: Px = Px {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    #[inline]
    pub fn rgb(self) -> Rgb {
        Rgb::new(self.r, self.g, self.b)
    }
    #[inline]
    pub fn opaque(c: Rgb) -> Px {
        Px {
            r: c.r,
            g: c.g,
            b: c.b,
            a: 1.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Canvas {
    w: usize,
    h: usize,
    px: Vec<Px>,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![Px::CLEAR; w * h],
        }
    }

    pub fn resize(&mut self, w: usize, h: usize) {
        if (w, h) != (self.w, self.h) {
            self.w = w;
            self.h = h;
            self.px = vec![Px::CLEAR; w * h];
        }
    }

    #[inline]
    pub fn w(&self) -> usize {
        self.w
    }
    #[inline]
    pub fn h(&self) -> usize {
        self.h
    }
    #[inline]
    pub fn fw(&self) -> f32 {
        self.w as f32
    }
    #[inline]
    pub fn fh(&self) -> f32 {
        self.h as f32
    }
    pub fn pixels(&self) -> &[Px] {
        &self.px
    }
    pub fn pixels_mut(&mut self) -> &mut [Px] {
        &mut self.px
    }

    #[inline]
    fn idx(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            None
        } else {
            Some(y as usize * self.w + x as usize)
        }
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> Px {
        self.idx(x, y).map_or(Px::CLEAR, |i| self.px[i])
    }

    /// Fill opaque.
    pub fn clear(&mut self, c: Rgb) {
        self.px.fill(Px::opaque(c));
    }

    /// Fill fully transparent (for offscreen layers).
    pub fn clear_transparent(&mut self) {
        self.px.fill(Px::CLEAR);
    }

    /// Source-over blend of a straight-alpha colour.
    #[inline]
    pub fn over(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if a <= 0.0 {
            return;
        }
        if let Some(i) = self.idx(x, y) {
            let a = a.min(1.0);
            let d = &mut self.px[i];
            let k = 1.0 - a;
            d.r = c.r * a + d.r * k;
            d.g = c.g * a + d.g * k;
            d.b = c.b * a + d.b * k;
            d.a = a + d.a * k;
        }
    }

    /// Additive light: `dst += c * k`. Alpha grows with the added energy.
    #[inline]
    pub fn add(&mut self, x: i32, y: i32, c: Rgb, k: f32) {
        if k <= 0.0 {
            return;
        }
        if let Some(i) = self.idx(x, y) {
            let d = &mut self.px[i];
            d.r += c.r * k;
            d.g += c.g * k;
            d.b += c.b * k;
            d.a = (d.a + k * c.max_channel()).min(1.0);
        }
    }

    /// Sub-pixel positioned point: bilinear distribution over 4 pixels.
    pub fn splat(&mut self, fx: f32, fy: f32, c: Rgb, a: f32, additive: bool) {
        let x = fx - 0.5;
        let y = fy - 0.5;
        let x0 = x.floor();
        let y0 = y.floor();
        let (tx, ty) = (x - x0, y - y0);
        let (xi, yi) = (x0 as i32, y0 as i32);
        let w = [
            (0, 0, (1.0 - tx) * (1.0 - ty)),
            (1, 0, tx * (1.0 - ty)),
            (0, 1, (1.0 - tx) * ty),
            (1, 1, tx * ty),
        ];
        for (dx, dy, k) in w {
            if additive {
                self.add(xi + dx, yi + dy, c, a * k);
            } else {
                self.over(xi + dx, yi + dy, c, a * k);
            }
        }
    }

    /// Anti-aliased capsule (thick segment). `width` in sub-pixels. Source-over.
    pub fn stroke(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: Rgb, a: f32) {
        let r = width * 0.5;
        let minx = (x0.min(x1) - r - 1.0).floor() as i32;
        let maxx = (x0.max(x1) + r + 1.0).ceil() as i32;
        let miny = (y0.min(y1) - r - 1.0).floor() as i32;
        let maxy = (y0.max(y1) + r + 1.0).ceil() as i32;
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len2 = (dx * dx + dy * dy).max(1e-9);
        for y in miny.max(0)..=maxy.min(self.h as i32 - 1) {
            for x in minx.max(0)..=maxx.min(self.w as i32 - 1) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let t = (((px - x0) * dx + (py - y0) * dy) / len2).clamp(0.0, 1.0);
                let (qx, qy) = (x0 + t * dx - px, y0 + t * dy - py);
                let d = (qx * qx + qy * qy).sqrt();
                let cov = (r + 0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.over(x, y, c, a * cov);
                }
            }
        }
    }

    /// Anti-aliased filled disc. Source-over.
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
        self.stroke(cx, cy, cx, cy, r * 2.0, c, a);
    }

    /// Soft additive glow with smooth falloff `(1 - d²/r²)²`.
    pub fn glow(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, k: f32) {
        if r <= 0.0 || k <= 0.0 {
            return;
        }
        let r2 = r * r;
        let minx = (cx - r).floor() as i32;
        let maxx = (cx + r).ceil() as i32;
        let miny = (cy - r).floor() as i32;
        let maxy = (cy + r).ceil() as i32;
        for y in miny.max(0)..=maxy.min(self.h as i32 - 1) {
            let dy = y as f32 + 0.5 - cy;
            for x in minx.max(0)..=maxx.min(self.w as i32 - 1) {
                let dx = x as f32 + 0.5 - cx;
                let d2 = dx * dx + dy * dy;
                if d2 < r2 {
                    let f = 1.0 - d2 / r2;
                    self.add(x, y, c, k * f * f);
                }
            }
        }
    }

    /// Horizontal span at row `y` from `x0` to `x1` with fractional (anti-aliased) ends.
    pub fn hspan(&mut self, y: i32, x0: f32, x1: f32, c: Rgb, a: f32) {
        if x1 <= x0 || y < 0 || y as usize >= self.h {
            return;
        }
        let xa = x0.max(0.0);
        let xb = x1.min(self.w as f32);
        if xb <= xa {
            return;
        }
        let ia = xa.floor() as i32;
        let ib = (xb.ceil() as i32 - 1).max(ia);
        for x in ia..=ib {
            let l = (x as f32).max(xa);
            let r = (x as f32 + 1.0).min(xb);
            let cov = (r - l).clamp(0.0, 1.0);
            self.over(x, y, c, a * cov);
        }
    }

    /// Axis-aligned rectangle, source-over (fractional horizontal edges).
    pub fn fill_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, a: f32) {
        let ya = y0.max(0.0);
        let yb = y1.min(self.h as f32);
        let mut y = ya.floor();
        while y < yb {
            let cov = ((y + 1.0).min(yb) - y.max(ya)).clamp(0.0, 1.0);
            self.hspan(y as i32, x0, x1, c, a * cov);
            y += 1.0;
        }
    }

    /// Fill opaque with a vertical gradient. `stops` are (y fraction 0..1, colour), sorted.
    pub fn vgradient(&mut self, stops: &[(f32, Rgb)]) {
        assert!(!stops.is_empty());
        for y in 0..self.h {
            let f = (y as f32 + 0.5) / self.h as f32;
            let c = sample_stops(stops, f);
            let row = &mut self.px[y * self.w..(y + 1) * self.w];
            row.fill(Px::opaque(c));
        }
    }

    /// Composite another canvas (same size) over this one with extra opacity.
    pub fn composite(&mut self, src: &Canvas, opacity: f32) {
        debug_assert_eq!((self.w, self.h), (src.w, src.h));
        for (d, s) in self.px.iter_mut().zip(&src.px) {
            let sa = s.a * opacity;
            if sa <= 0.0 && s.r + s.g + s.b <= 0.0 {
                continue;
            }
            let k = 1.0 - sa;
            d.r = s.r * opacity + d.r * k;
            d.g = s.g * opacity + d.g * k;
            d.b = s.b * opacity + d.b * k;
            d.a = sa + d.a * k;
        }
    }

    /// Add another canvas's light onto this one.
    pub fn composite_add(&mut self, src: &Canvas, k: f32) {
        debug_assert_eq!((self.w, self.h), (src.w, src.h));
        for (d, s) in self.px.iter_mut().zip(&src.px) {
            d.r += s.r * k;
            d.g += s.g * k;
            d.b += s.b * k;
            d.a = (d.a + s.a * k).min(1.0);
        }
    }

    /// Separable box blur, `passes` times (3 passes ≈ gaussian).
    pub fn blur(&mut self, radius: usize, passes: usize) {
        if radius == 0 || self.w == 0 || self.h == 0 {
            return;
        }
        let mut tmp = vec![Px::CLEAR; self.w * self.h];
        for _ in 0..passes {
            box_pass(&self.px, &mut tmp, self.w, self.h, radius, true);
            box_pass(&tmp, &mut self.px, self.w, self.h, radius, false);
        }
    }

    /// Cheap bloom: bright parts are extracted at half resolution, blurred, and added
    /// back with bilinear upsampling. `radius` is in full-resolution pixels.
    pub fn bloom(&mut self, threshold: f32, radius: usize, strength: f32) {
        let (hw, hh) = (self.w.div_ceil(2), self.h.div_ceil(2));
        if hw == 0 || hh == 0 {
            return;
        }
        let mut layer = Canvas::new(hw, hh);
        let mut any = false;
        for y in 0..hh {
            for x in 0..hw {
                let mut acc = Px::CLEAR;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((2 * x + dx).min(self.w - 1), (2 * y + dy).min(self.h - 1));
                    let s = self.px[sy * self.w + sx];
                    let l = s.rgb().luminance();
                    if l > threshold {
                        let k = (l - threshold) / l.max(1e-6) * 0.25;
                        acc.r += s.r * k;
                        acc.g += s.g * k;
                        acc.b += s.b * k;
                        any = true;
                    }
                }
                acc.a = 1.0;
                layer.px[y * hw + x] = acc;
            }
        }
        if !any {
            return;
        }
        layer.blur(radius.div_ceil(2).max(1), 2);
        // Bilinear upsample with per-axis taps precomputed once (no per-pixel floor/clamp).
        let taps = |n: usize, m: usize| -> Vec<(usize, usize, f32)> {
            (0..n)
                .map(|i| {
                    let f = ((i as f32 + 0.5) * 0.5 - 0.5).max(0.0);
                    let i0 = (f as usize).min(m - 1);
                    (i0, (i0 + 1).min(m - 1), f - i0 as f32)
                })
                .collect()
        };
        let (tx, ty) = (taps(self.w, hw), taps(self.h, hh));
        for (y, &(y0, y1, fy)) in ty.iter().enumerate() {
            let (r0, r1) = (
                &layer.px[y0 * hw..y0 * hw + hw],
                &layer.px[y1 * hw..y1 * hw + hw],
            );
            let row = &mut self.px[y * self.w..(y + 1) * self.w];
            for (p, &(x0, x1, fx)) in row.iter_mut().zip(&tx) {
                let (a, b, c, d) = (r0[x0], r0[x1], r1[x0], r1[x1]);
                let w00 = (1.0 - fx) * (1.0 - fy) * strength;
                let w10 = fx * (1.0 - fy) * strength;
                let w01 = (1.0 - fx) * fy * strength;
                let w11 = fx * fy * strength;
                p.r += a.r * w00 + b.r * w10 + c.r * w01 + d.r * w11;
                p.g += a.g * w00 + b.g * w10 + c.g * w01 + d.g * w11;
                p.b += a.b * w00 + b.b * w10 + c.b * w01 + d.b * w11;
            }
        }
    }

    /// Multiply all colour by `k` (fade to black).
    pub fn scale(&mut self, k: f32) {
        for p in &mut self.px {
            p.r *= k;
            p.g *= k;
            p.b *= k;
        }
    }
}

fn box_pass(src: &[Px], dst: &mut [Px], w: usize, h: usize, r: usize, horizontal: bool) {
    let (n, m) = if horizontal { (h, w) } else { (w, h) };
    let at = |line: usize, i: usize| {
        if horizontal {
            line * w + i
        } else {
            i * w + line
        }
    };
    let norm = 1.0 / (2 * r + 1) as f32;
    for line in 0..n {
        let mut acc = Px::CLEAR;
        // Clamp-to-edge window.
        for k in 0..=2 * r {
            let i = (k as isize - r as isize).clamp(0, m as isize - 1) as usize;
            let p = src[at(line, i)];
            acc.r += p.r;
            acc.g += p.g;
            acc.b += p.b;
            acc.a += p.a;
        }
        for i in 0..m {
            dst[at(line, i)] = Px {
                r: acc.r * norm,
                g: acc.g * norm,
                b: acc.b * norm,
                a: acc.a * norm,
            };
            let out = (i as isize - r as isize).clamp(0, m as isize - 1) as usize;
            let inn = (i as isize + r as isize + 1).clamp(0, m as isize - 1) as usize;
            let (po, pi) = (src[at(line, out)], src[at(line, inn)]);
            acc.r += pi.r - po.r;
            acc.g += pi.g - po.g;
            acc.b += pi.b - po.b;
            acc.a += pi.a - po.a;
        }
    }
}

/// Piecewise-linear (in OKLab) sampling of colour stops at `f` in 0..1.
pub fn sample_stops(stops: &[(f32, Rgb)], f: f32) -> Rgb {
    if f <= stops[0].0 {
        return stops[0].1;
    }
    for w in stops.windows(2) {
        let (a, b) = (w[0], w[1]);
        if f <= b.0 {
            let t = (f - a.0) / (b.0 - a.0).max(1e-6);
            return a.1.mix_ok(b.1, t);
        }
    }
    stops[stops.len() - 1].1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn over_and_add() {
        let mut c = Canvas::new(4, 4);
        c.clear(Rgb::BLACK);
        c.over(1, 1, Rgb::WHITE, 0.5);
        assert!((c.get(1, 1).r - 0.5).abs() < 1e-6);
        c.add(1, 1, Rgb::WHITE, 0.25);
        assert!((c.get(1, 1).r - 0.75).abs() < 1e-6);
        // Out of bounds is a no-op, never a panic.
        c.over(-1, 99, Rgb::WHITE, 1.0);
        c.disc(-50.0, -50.0, 3.0, Rgb::WHITE, 1.0);
    }

    #[test]
    fn blur_preserves_energy_roughly() {
        let mut c = Canvas::new(16, 16);
        c.add(8, 8, Rgb::WHITE, 1.0);
        c.blur(2, 2);
        let sum: f32 = c.pixels().iter().map(|p| p.r).sum();
        assert!((sum - 1.0).abs() < 0.05, "{sum}");
    }
}
