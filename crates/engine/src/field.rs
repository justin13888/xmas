//! Grid helpers: a 2D scalar field, a 1D heightmap with granular slumping
//! (angle of repose), and flood fill.

use std::collections::VecDeque;

#[derive(Clone, Debug)]
pub struct Field {
    pub w: usize,
    pub h: usize,
    pub v: Vec<f32>,
}

impl Field {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            v: vec![0.0; w * h],
        }
    }
    #[inline]
    pub fn idx(&self, x: usize, y: usize) -> usize {
        y * self.w + x
    }
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> f32 {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            0.0
        } else {
            self.v[y as usize * self.w + x as usize]
        }
    }
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, val: f32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
            self.v[i] = val;
        }
    }
    /// Bilinear sample at continuous coordinates (cell centres at +0.5).
    pub fn sample(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x - 0.5, y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (tx, ty) = (x - x0, y - y0);
        let (xi, yi) = (x0 as i32, y0 as i32);
        let a = self.get(xi, yi) * (1.0 - tx) + self.get(xi + 1, yi) * tx;
        let b = self.get(xi, yi + 1) * (1.0 - tx) + self.get(xi + 1, yi + 1) * tx;
        a * (1.0 - ty) + b * ty
    }
    pub fn fill(&mut self, val: f32) {
        self.v.fill(val);
    }

    /// 4-connected flood fill from `(x, y)` over cells where `pass(value)` is true.
    /// Returns visited indices in BFS order (useful for "spreading" reveals).
    pub fn flood(&self, x: usize, y: usize, pass: impl Fn(f32) -> bool) -> Vec<usize> {
        let mut seen = vec![false; self.w * self.h];
        let mut out = Vec::new();
        let mut q = VecDeque::new();
        if x < self.w && y < self.h && pass(self.v[self.idx(x, y)]) {
            q.push_back((x, y));
            seen[self.idx(x, y)] = true;
        }
        while let Some((cx, cy)) = q.pop_front() {
            out.push(self.idx(cx, cy));
            let n = [
                (cx.wrapping_sub(1), cy),
                (cx + 1, cy),
                (cx, cy.wrapping_sub(1)),
                (cx, cy + 1),
            ];
            for (nx, ny) in n {
                if nx < self.w && ny < self.h {
                    let i = self.idx(nx, ny);
                    if !seen[i] && pass(self.v[i]) {
                        seen[i] = true;
                        q.push_back((nx, ny));
                    }
                }
            }
        }
        out
    }
}

/// Column heights (e.g. snow depth along the ground).
#[derive(Clone, Debug)]
pub struct Heightmap {
    pub h: Vec<f32>,
}

impl Heightmap {
    pub fn new(n: usize) -> Self {
        Self { h: vec![0.0; n] }
    }
    pub fn len(&self) -> usize {
        self.h.len()
    }
    pub fn is_empty(&self) -> bool {
        self.h.is_empty()
    }
    /// Height at a continuous x (linear interpolation).
    pub fn at(&self, x: f32) -> f32 {
        if self.h.is_empty() {
            return 0.0;
        }
        let x = x.clamp(0.0, (self.h.len() - 1) as f32);
        let i = x.floor() as usize;
        let j = (i + 1).min(self.h.len() - 1);
        let t = x - i as f32;
        self.h[i] * (1.0 - t) + self.h[j] * t
    }
    /// Deposit `amount` at column `i`.
    pub fn deposit(&mut self, i: usize, amount: f32) {
        if let Some(v) = self.h.get_mut(i) {
            *v += amount;
        }
    }
    /// Granular relaxation: neighbours may differ by at most `max_slope`; excess slides down.
    pub fn slump(&mut self, max_slope: f32, rate: f32) {
        let n = self.h.len();
        for i in 0..n.saturating_sub(1) {
            let d = self.h[i] - self.h[i + 1];
            if d.abs() > max_slope {
                let m = (d.abs() - max_slope) * 0.5 * rate * d.signum();
                self.h[i] -= m;
                self.h[i + 1] += m;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slump_conserves_mass() {
        let mut hm = Heightmap::new(20);
        hm.deposit(10, 10.0);
        for _ in 0..200 {
            hm.slump(0.5, 1.0);
        }
        let s: f32 = hm.h.iter().sum();
        assert!((s - 10.0).abs() < 1e-3);
        assert!(hm.h[10] < 5.0);
    }

    #[test]
    fn flood_counts_region() {
        let mut f = Field::new(5, 5);
        f.fill(1.0);
        f.set(2, 0, 0.0);
        f.set(2, 1, 0.0);
        f.set(2, 2, 0.0);
        f.set(2, 3, 0.0);
        f.set(2, 4, 0.0);
        assert_eq!(f.flood(0, 0, |v| v > 0.5).len(), 10);
    }
}
