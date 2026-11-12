//! Minimal RGB8 image with PNG I/O and the few ops the tooling needs.

use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbImage {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

impl RgbImage {
    pub fn new(w: usize, h: usize, fill: [u8; 3]) -> Self {
        let mut data = Vec::with_capacity(w * h * 3);
        for _ in 0..w * h {
            data.extend_from_slice(&fill);
        }
        Self { w, h, data }
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.w + x) * 3;
        [self.data[i], self.data[i + 1], self.data[i + 2]]
    }

    #[inline]
    pub fn put(&mut self, x: usize, y: usize, c: [u8; 3]) {
        if x < self.w && y < self.h {
            let i = (y * self.w + x) * 3;
            self.data[i..i + 3].copy_from_slice(&c);
        }
    }

    /// Blend `c` over the pixel with coverage `a` (sRGB-space lerp; fine for glyph AA).
    #[inline]
    pub fn blend(&mut self, x: usize, y: usize, c: [u8; 3], a: f32) {
        if x < self.w && y < self.h && a > 0.0 {
            let i = (y * self.w + x) * 3;
            for k in 0..3 {
                let d = self.data[i + k] as f32;
                self.data[i + k] = (d + (c[k] as f32 - d) * a.min(1.0) + 0.5) as u8;
            }
        }
    }

    pub fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: [u8; 3]) {
        let x1 = (x + w).min(self.w);
        let y1 = (y + h).min(self.h);
        for yy in y.min(self.h)..y1 {
            let row = yy * self.w * 3;
            for xx in x.min(self.w)..x1 {
                let i = row + xx * 3;
                self.data[i..i + 3].copy_from_slice(&c);
            }
        }
    }

    pub fn blit(&mut self, src: &RgbImage, x: usize, y: usize) {
        for sy in 0..src.h {
            let dy = y + sy;
            if dy >= self.h {
                break;
            }
            let n = src.w.min(self.w.saturating_sub(x));
            if n == 0 {
                break;
            }
            let s = sy * src.w * 3;
            let d = (dy * self.w + x) * 3;
            self.data[d..d + n * 3].copy_from_slice(&src.data[s..s + n * 3]);
        }
    }

    /// Crop a window (clamped to bounds).
    pub fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> RgbImage {
        let mut out = RgbImage::new(w, h, [0; 3]);
        for yy in 0..h {
            for xx in 0..w {
                let (sx, sy) = ((x + xx).min(self.w - 1), (y + yy).min(self.h - 1));
                out.put(xx, yy, self.get(sx, sy));
            }
        }
        out
    }

    /// Nearest-neighbour downscale by an integer factor (box average).
    pub fn downscale(&self, k: usize) -> RgbImage {
        if k <= 1 {
            return self.clone();
        }
        let (w, h) = (self.w / k, self.h / k);
        let mut out = RgbImage::new(w, h, [0; 3]);
        for y in 0..h {
            for x in 0..w {
                let mut s = [0u32; 3];
                for dy in 0..k {
                    for dx in 0..k {
                        let c = self.get(x * k + dx, y * k + dy);
                        for i in 0..3 {
                            s[i] += c[i] as u32;
                        }
                    }
                }
                let n = (k * k) as u32;
                out.put(x, y, [(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8]);
            }
        }
        out
    }

    /// Linear crossfade toward `other` (same size) by `t`.
    pub fn mix(&mut self, other: &RgbImage, t: f32) {
        let t = t.clamp(0.0, 1.0);
        for (d, s) in self.data.iter_mut().zip(&other.data) {
            *d = (*d as f32 + (*s as f32 - *d as f32) * t + 0.5) as u8;
        }
    }

    /// Multiply toward black by `k` in 0..1.
    pub fn fade(&mut self, k: f32) {
        let k = k.clamp(0.0, 1.0);
        for d in &mut self.data {
            *d = (*d as f32 * k + 0.5) as u8;
        }
    }

    pub fn save_png(&self, path: &Path) -> std::io::Result<()> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        let f = BufWriter::new(File::create(path)?);
        let mut enc = png::Encoder::new(f, self.w as u32, self.h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut wr = enc.write_header().map_err(std::io::Error::other)?;
        wr.write_image_data(&self.data)
            .map_err(std::io::Error::other)?;
        Ok(())
    }

    pub fn load_png(path: &Path) -> std::io::Result<RgbImage> {
        let dec = png::Decoder::new(BufReader::new(File::open(path)?));
        let mut r = dec.read_info().map_err(std::io::Error::other)?;
        let mut buf = vec![0; r.output_buffer_size().unwrap_or(0)];
        let info = r.next_frame(&mut buf).map_err(std::io::Error::other)?;
        let (w, h) = (info.width as usize, info.height as usize);
        let data = match info.color_type {
            png::ColorType::Rgb => buf[..w * h * 3].to_vec(),
            png::ColorType::Rgba => buf[..w * h * 4]
                .chunks(4)
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect(),
            other => {
                return Err(std::io::Error::other(format!(
                    "unsupported PNG colour type {other:?}"
                )));
            }
        };
        Ok(RgbImage { w, h, data })
    }
}
