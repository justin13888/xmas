//! A test card exercising every canvas primitive. Not art: it backs the engine's
//! golden-frame tests and the end-to-end tooling check.

use crate::prelude::*;

pub struct TestCard {
    size: Size,
    noise: Noise,
    rng: Rng,
    t: f32,
    dots: Vec<(f32, f32, f32)>,
}

const PALETTE: Palette = Palette(&[0x0b1020, 0x22325a, 0x7aa6c2, 0xe8dcc4, 0xd9a35b, 0x9c4a3c]);

impl Piece for TestCard {
    fn meta() -> Meta {
        Meta {
            name: "testcard",
            title: "Test card",
            tagline: "Engine primitives (not art)",
            mode: Mode::Half,
            palette: PALETTE,
            triggers: &["flash"],
            clip_offset: 0.0,
            clip_events: &[],
        }
    }

    fn new(seed: u64, size: Size) -> Self {
        let mut rng = Rng::new(seed);
        let dots = (0..40)
            .map(|_| (rng.f32(), rng.f32(), rng.range(0.3, 1.0)))
            .collect();
        Self {
            size,
            noise: Noise::new(seed),
            rng,
            t: 0.0,
            dots,
        }
    }

    fn resize(&mut self, size: Size) {
        self.size = size;
    }

    fn update(&mut self, t: &Tick) {
        self.t += t.dt;
        // Consume RNG every tick so determinism tests cover stateful randomness.
        let i = (self.rng.next_u32() as usize) % self.dots.len();
        self.dots[i].2 = (self.dots[i].2 + self.rng.signed() * 0.05).clamp(0.2, 1.0);
    }

    fn draw(&self, c: &mut Canvas) {
        let (w, h) = (c.fw(), c.fh());
        c.vgradient(&[
            (0.0, PALETTE.get(0)),
            (0.7, PALETTE.get(1)),
            (1.0, PALETTE.get(0)),
        ]);
        // Noise band.
        for y in 0..(h * 0.25) as i32 {
            for x in 0..c.w() as i32 {
                let n = self
                    .noise
                    .warp2(x as f32 * 0.05, y as f32 * 0.05, self.t * 0.2, 1.5, 3);
                c.add(x, y, PALETTE.get(2), (n * 0.5 + 0.5) * 0.25);
            }
        }
        for &(x, y, b) in &self.dots {
            c.splat(x * w, y * h, PALETTE.get(3), b, true);
        }
        c.disc(w * 0.3, h * 0.6, h * 0.08, PALETTE.get(5), 0.9);
        c.glow(w * 0.7, h * 0.6, h * 0.15, PALETTE.get(4), 0.6);
        c.stroke(
            w * 0.1,
            h * 0.9,
            w * 0.9,
            h * (0.8 + 0.05 * self.t.sin()),
            1.5,
            PALETTE.get(3),
            0.8,
        );
        c.fill_rect(w * 0.45, h * 0.3, w * 0.55, h * 0.45, PALETTE.get(3), 0.5);
    }
}
