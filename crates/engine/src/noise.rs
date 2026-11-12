//! Seeded gradient (simplex) and value noise in 2D/3D, plus fBm and domain warping.
//! Outputs are roughly in [-1, 1].

use crate::rng::Rng;

#[derive(Clone)]
pub struct Noise {
    perm: [u8; 512],
}

const GRAD3: [[f32; 3]; 12] = [
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [-1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0],
    [0.0, -1.0, -1.0],
];

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl Noise {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0x006E_6F69_7365);
        let mut p: [u8; 256] = std::array::from_fn(|i| i as u8);
        for i in (1..256).rev() {
            let j = (rng.next_u32() % (i as u32 + 1)) as usize;
            p.swap(i, j);
        }
        let mut perm = [0u8; 512];
        for i in 0..512 {
            perm[i] = p[i & 255];
        }
        Noise { perm }
    }

    #[inline]
    fn p(&self, i: i32) -> usize {
        self.perm[(i & 511) as usize] as usize
    }

    #[inline]
    fn h2(&self, x: i32, y: i32) -> usize {
        self.p(x + self.p(y) as i32)
    }

    #[inline]
    fn h3(&self, x: i32, y: i32, z: i32) -> usize {
        self.p(x + self.p(y + self.p(z) as i32) as i32)
    }

    /// 2D simplex noise.
    pub fn simplex2(&self, x: f32, y: f32) -> f32 {
        const F2: f32 = 0.366_025_4; // (sqrt(3)-1)/2
        const G2: f32 = 0.211_324_87; // (3-sqrt(3))/6
        let s = (x + y) * F2;
        let i = (x + s).floor();
        let j = (y + s).floor();
        let t = (i + j) * G2;
        let x0 = x - (i - t);
        let y0 = y - (j - t);
        let (i1, j1) = if x0 > y0 { (1, 0) } else { (0, 1) };
        let x1 = x0 - i1 as f32 + G2;
        let y1 = y0 - j1 as f32 + G2;
        let x2 = x0 - 1.0 + 2.0 * G2;
        let y2 = y0 - 1.0 + 2.0 * G2;
        let (ii, jj) = (i as i32 & 255, j as i32 & 255);
        let corner = |gx: f32, gy: f32, h: usize| {
            let t = 0.5 - gx * gx - gy * gy;
            if t < 0.0 {
                0.0
            } else {
                let g = GRAD3[h % 12];
                let t2 = t * t;
                t2 * t2 * (g[0] * gx + g[1] * gy)
            }
        };
        let n0 = corner(x0, y0, self.h2(ii, jj));
        let n1 = corner(x1, y1, self.h2(ii + i1, jj + j1));
        let n2 = corner(x2, y2, self.h2(ii + 1, jj + 1));
        70.0 * (n0 + n1 + n2)
    }

    /// 3D simplex noise.
    pub fn simplex3(&self, x: f32, y: f32, z: f32) -> f32 {
        const F3: f32 = 1.0 / 3.0;
        const G3: f32 = 1.0 / 6.0;
        let s = (x + y + z) * F3;
        let i = (x + s).floor();
        let j = (y + s).floor();
        let k = (z + s).floor();
        let t = (i + j + k) * G3;
        let x0 = x - (i - t);
        let y0 = y - (j - t);
        let z0 = z - (k - t);
        let (i1, j1, k1, i2, j2, k2) = if x0 >= y0 {
            if y0 >= z0 {
                (1, 0, 0, 1, 1, 0)
            } else if x0 >= z0 {
                (1, 0, 0, 1, 0, 1)
            } else {
                (0, 0, 1, 1, 0, 1)
            }
        } else if y0 < z0 {
            (0, 0, 1, 0, 1, 1)
        } else if x0 < z0 {
            (0, 1, 0, 0, 1, 1)
        } else {
            (0, 1, 0, 1, 1, 0)
        };
        let x1 = x0 - i1 as f32 + G3;
        let y1 = y0 - j1 as f32 + G3;
        let z1 = z0 - k1 as f32 + G3;
        let x2 = x0 - i2 as f32 + 2.0 * G3;
        let y2 = y0 - j2 as f32 + 2.0 * G3;
        let z2 = z0 - k2 as f32 + 2.0 * G3;
        let x3 = x0 - 1.0 + 3.0 * G3;
        let y3 = y0 - 1.0 + 3.0 * G3;
        let z3 = z0 - 1.0 + 3.0 * G3;
        let (ii, jj, kk) = (i as i32 & 255, j as i32 & 255, k as i32 & 255);
        let corner = |gx: f32, gy: f32, gz: f32, h: usize| {
            let t = 0.6 - gx * gx - gy * gy - gz * gz;
            if t < 0.0 {
                0.0
            } else {
                let g = GRAD3[h % 12];
                let t2 = t * t;
                t2 * t2 * (g[0] * gx + g[1] * gy + g[2] * gz)
            }
        };
        let n0 = corner(x0, y0, z0, self.h3(ii, jj, kk));
        let n1 = corner(x1, y1, z1, self.h3(ii + i1, jj + j1, kk + k1));
        let n2 = corner(x2, y2, z2, self.h3(ii + i2, jj + j2, kk + k2));
        let n3 = corner(x3, y3, z3, self.h3(ii + 1, jj + 1, kk + 1));
        32.0 * (n0 + n1 + n2 + n3)
    }

    /// 2D value noise (smooth, blobby; cheaper than simplex).
    pub fn value2(&self, x: f32, y: f32) -> f32 {
        let (xf, yf) = (x.floor(), y.floor());
        let (xi, yi) = (xf as i32, yf as i32);
        let (u, v) = (fade(x - xf), fade(y - yf));
        let c = |dx: i32, dy: i32| self.h2(xi + dx, yi + dy) as f32 / 127.5 - 1.0;
        lerp(lerp(c(0, 0), c(1, 0), u), lerp(c(0, 1), c(1, 1), u), v)
    }

    /// 3D value noise.
    pub fn value3(&self, x: f32, y: f32, z: f32) -> f32 {
        let (xf, yf, zf) = (x.floor(), y.floor(), z.floor());
        let (xi, yi, zi) = (xf as i32, yf as i32, zf as i32);
        let (u, v, w) = (fade(x - xf), fade(y - yf), fade(z - zf));
        let c = |dx: i32, dy: i32, dz: i32| self.h3(xi + dx, yi + dy, zi + dz) as f32 / 127.5 - 1.0;
        let a = lerp(
            lerp(c(0, 0, 0), c(1, 0, 0), u),
            lerp(c(0, 1, 0), c(1, 1, 0), u),
            v,
        );
        let b = lerp(
            lerp(c(0, 0, 1), c(1, 0, 1), u),
            lerp(c(0, 1, 1), c(1, 1, 1), u),
            v,
        );
        lerp(a, b, w)
    }

    /// Fractal Brownian motion over 2D simplex. Normalized to about [-1, 1].
    pub fn fbm2(&self, x: f32, y: f32, octaves: u32) -> f32 {
        let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
        for o in 0..octaves {
            // Offset each octave to decorrelate the lattice origins.
            let off = o as f32 * 17.13;
            sum += amp * self.simplex2(x * freq + off, y * freq - off);
            norm += amp;
            amp *= 0.5;
            freq *= 2.03;
        }
        sum / norm
    }

    /// fBm over 3D simplex (use z as time for evolving 2D fields).
    pub fn fbm3(&self, x: f32, y: f32, z: f32, octaves: u32) -> f32 {
        let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
        for o in 0..octaves {
            let off = o as f32 * 17.13;
            sum += amp * self.simplex3(x * freq + off, y * freq - off, z * freq);
            norm += amp;
            amp *= 0.5;
            freq *= 2.03;
        }
        sum / norm
    }

    /// Domain-warped fBm: q = fbm(p), result = fbm(p + k*q). Returns about [-1, 1].
    pub fn warp2(&self, x: f32, y: f32, z: f32, k: f32, octaves: u32) -> f32 {
        let qx = self.fbm3(x, y, z, 2);
        let qy = self.fbm3(x + 5.2, y + 1.3, z, 2);
        self.fbm3(x + k * qx, y + k * qy, z, octaves)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_and_seeded() {
        let a = Noise::new(1);
        let b = Noise::new(2);
        let mut differs = false;
        for i in 0..500 {
            let (x, y) = (i as f32 * 0.37, i as f32 * 0.11);
            let v = a.simplex2(x, y);
            assert!((-1.01..=1.01).contains(&v), "simplex2 {v}");
            let v3 = a.simplex3(x, y, 0.3 * x);
            assert!((-1.01..=1.01).contains(&v3), "simplex3 {v3}");
            assert!((-1.01..=1.01).contains(&a.value2(x, y)));
            differs |= (v - b.simplex2(x, y)).abs() > 1e-3;
        }
        assert!(differs);
    }
}
