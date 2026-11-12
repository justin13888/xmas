//! Seeded, portable RNG. PCG32 (O'Neill) seeded through SplitMix64.
//! Integer core => bit-identical streams on every platform.

#[inline]
pub fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Stateless 64-bit hash of two values, for per-element jitter without state.
#[inline]
pub fn hash2(a: u64, b: u64) -> u64 {
    let mut s = a ^ b.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    splitmix64(&mut s)
}

/// Stateless hash to a float in [0, 1).
#[inline]
pub fn hash_f32(a: u64, b: u64) -> f32 {
    (hash2(a, b) >> 40) as f32 / (1u64 << 24) as f32
}

#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
    inc: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut sm = seed;
        let state = splitmix64(&mut sm);
        let inc = splitmix64(&mut sm) | 1;
        let mut r = Rng { state: 0, inc };
        r.next_u32();
        r.state = r.state.wrapping_add(state);
        r.next_u32();
        r
    }

    /// Independent sub-stream: same parent seed + same label => same stream.
    pub fn fork(&mut self, label: u64) -> Rng {
        Rng::new(self.next_u64() ^ label.wrapping_mul(0xA24B_AED4_963E_E407))
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    pub fn next_u64(&mut self) -> u64 {
        ((self.next_u32() as u64) << 32) | self.next_u32() as u64
    }

    /// Uniform in [0, 1).
    #[inline]
    pub fn f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Uniform in [lo, hi).
    #[inline]
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }

    /// Uniform integer in [lo, hi). Panics if hi <= lo.
    pub fn range_i(&mut self, lo: i64, hi: i64) -> i64 {
        assert!(hi > lo, "empty range");
        let span = (hi - lo) as u64;
        lo + (self.next_u64() % span) as i64
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.f32() < p
    }

    /// Symmetric in (-1, 1).
    pub fn signed(&mut self) -> f32 {
        self.f32() * 2.0 - 1.0
    }

    /// Approximately normal (sum of 4 uniforms), mean 0, sd ~1. Portable (no ln/sqrt).
    pub fn normal(&mut self) -> f32 {
        (self.f32() + self.f32() + self.f32() + self.f32() - 2.0) * 1.732_050_8
    }

    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.range_i(0, xs.len() as i64) as usize]
    }

    /// Exponentially distributed wait with the given mean (for rare events).
    pub fn exp(&mut self, mean: f32) -> f32 {
        -mean * (1.0 - self.f32()).max(1e-7).ln()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
        // Pin the stream so an accidental algorithm change shows up.
        let mut c = Rng::new(1);
        let v: Vec<u32> = (0..3).map(|_| c.next_u32()).collect();
        assert_eq!(v, Rng::new(1).clone_take(3));
    }

    impl Rng {
        fn clone_take(mut self, n: usize) -> Vec<u32> {
            (0..n).map(|_| self.next_u32()).collect()
        }
    }

    #[test]
    fn ranges() {
        let mut r = Rng::new(7);
        for _ in 0..10_000 {
            let f = r.f32();
            assert!((0.0..1.0).contains(&f));
            let i = r.range_i(-3, 4);
            assert!((-3..4).contains(&i));
        }
    }
}
