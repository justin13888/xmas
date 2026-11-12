//! Colour math. Everything inside the engine is **linear-light** RGB in f32;
//! conversion to sRGB happens only at encode time.

use std::ops::{Add, AddAssign, Mul, Sub};

/// Linear-light RGB colour (not premultiplied, no alpha).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb::new(0.0, 0.0, 0.0);
    pub const WHITE: Rgb = Rgb::new(1.0, 1.0, 1.0);

    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    /// From a `0xRRGGBB` sRGB hex literal.
    pub fn hex(hex: u32) -> Self {
        Self::from_srgb8([(hex >> 16) as u8, (hex >> 8) as u8, hex as u8])
    }

    pub fn from_srgb8(c: [u8; 3]) -> Self {
        Self::new(
            srgb_to_linear(c[0] as f32 / 255.0),
            srgb_to_linear(c[1] as f32 / 255.0),
            srgb_to_linear(c[2] as f32 / 255.0),
        )
    }

    /// Gamma-encoded sRGB components in 0..1 (unclamped input is clamped).
    pub fn to_srgb(self) -> [f32; 3] {
        [
            linear_to_srgb(self.r.clamp(0.0, 1.0)),
            linear_to_srgb(self.g.clamp(0.0, 1.0)),
            linear_to_srgb(self.b.clamp(0.0, 1.0)),
        ]
    }

    pub fn to_srgb8(self) -> [u8; 3] {
        let s = self.to_srgb();
        [
            (s[0] * 255.0 + 0.5) as u8,
            (s[1] * 255.0 + 0.5) as u8,
            (s[2] * 255.0 + 0.5) as u8,
        ]
    }

    /// Relative luminance in linear light.
    pub fn luminance(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }

    pub fn lerp(self, o: Rgb, t: f32) -> Rgb {
        self + (o - self) * t
    }

    /// Perceptual interpolation through OKLab.
    pub fn mix_ok(self, o: Rgb, t: f32) -> Rgb {
        let a = Oklab::from(self);
        let b = Oklab::from(o);
        Oklab {
            l: a.l + (b.l - a.l) * t,
            a: a.a + (b.a - a.a) * t,
            b: a.b + (b.b - a.b) * t,
        }
        .into()
    }

    pub fn max_channel(self) -> f32 {
        self.r.max(self.g).max(self.b)
    }
}

impl Add for Rgb {
    type Output = Rgb;
    fn add(self, o: Rgb) -> Rgb {
        Rgb::new(self.r + o.r, self.g + o.g, self.b + o.b)
    }
}
impl AddAssign for Rgb {
    fn add_assign(&mut self, o: Rgb) {
        *self = *self + o;
    }
}
impl Sub for Rgb {
    type Output = Rgb;
    fn sub(self, o: Rgb) -> Rgb {
        Rgb::new(self.r - o.r, self.g - o.g, self.b - o.b)
    }
}
impl Mul<f32> for Rgb {
    type Output = Rgb;
    fn mul(self, k: f32) -> Rgb {
        Rgb::new(self.r * k, self.g * k, self.b * k)
    }
}
impl Mul<Rgb> for Rgb {
    type Output = Rgb;
    fn mul(self, o: Rgb) -> Rgb {
        Rgb::new(self.r * o.r, self.g * o.g, self.b * o.b)
    }
}

/// Linear RGB + straight alpha, used as a drawing source.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rgba {
    pub rgb: Rgb,
    pub a: f32,
}

impl Rgba {
    pub const fn new(rgb: Rgb, a: f32) -> Self {
        Self { rgb, a }
    }
}

#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
pub fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Rec.709 luma of gamma-encoded sRGB (0..1). Used by the taste metrics.
pub fn luma_srgb8(c: [u8; 3]) -> f32 {
    (0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32) / 255.0
}

/// OKLab (Björn Ottosson). `l` in 0..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Oklab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

impl Oklab {
    pub fn chroma(self) -> f32 {
        (self.a * self.a + self.b * self.b).sqrt()
    }
    /// Hue angle in degrees, 0..360.
    pub fn hue_deg(self) -> f32 {
        let h = self.b.atan2(self.a).to_degrees();
        if h < 0.0 { h + 360.0 } else { h }
    }
    /// Build from lightness / chroma / hue (degrees).
    pub fn lch(l: f32, c: f32, h_deg: f32) -> Self {
        let h = h_deg.to_radians();
        Self {
            l,
            a: c * h.cos(),
            b: c * h.sin(),
        }
    }
}

impl From<Rgb> for Oklab {
    fn from(c: Rgb) -> Self {
        let l = 0.412_221_46 * c.r + 0.536_332_55 * c.g + 0.051_445_995 * c.b;
        let m = 0.211_903_5 * c.r + 0.680_699_5 * c.g + 0.107_396_96 * c.b;
        let s = 0.088_302_46 * c.r + 0.281_718_85 * c.g + 0.629_978_7 * c.b;
        let (l, m, s) = (l.max(0.0).cbrt(), m.max(0.0).cbrt(), s.max(0.0).cbrt());
        Oklab {
            l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
            a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
            b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
        }
    }
}

impl From<Oklab> for Rgb {
    fn from(c: Oklab) -> Self {
        let l = c.l + 0.396_337_78 * c.a + 0.215_803_76 * c.b;
        let m = c.l - 0.105_561_346 * c.a - 0.063_854_17 * c.b;
        let s = c.l - 0.089_484_18 * c.a - 1.291_485_5 * c.b;
        let (l, m, s) = (l * l * l, m * m * m, s * s * s);
        Rgb::new(
            (4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s).max(0.0),
            (-1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s).max(0.0),
            (-0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s).max(0.0),
        )
    }
}

/// A piece's declared palette: 5–7 sRGB hex colours. Index 0 is the background.
#[derive(Clone, Copy, Debug)]
pub struct Palette(pub &'static [u32]);

impl Palette {
    pub fn get(&self, i: usize) -> Rgb {
        Rgb::hex(self.0[i % self.0.len()])
    }
    pub fn bg(&self) -> Rgb {
        self.get(0)
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn colors(&self) -> impl Iterator<Item = Rgb> + '_ {
        self.0.iter().map(|&h| Rgb::hex(h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_roundtrip() {
        for v in [0u8, 1, 17, 128, 200, 255] {
            let c = Rgb::from_srgb8([v, v, v]);
            assert_eq!(c.to_srgb8(), [v, v, v]);
        }
    }

    #[test]
    fn oklab_roundtrip() {
        let c = Rgb::hex(0x3a7bd5);
        let back: Rgb = Oklab::from(c).into();
        assert!((c.r - back.r).abs() < 1e-3);
        assert!((c.g - back.g).abs() < 1e-3);
        assert!((c.b - back.b).abs() < 1e-3);
        let white = Oklab::from(Rgb::WHITE);
        assert!((white.l - 1.0).abs() < 1e-3 && white.chroma() < 1e-3);
    }
}
