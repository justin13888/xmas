//! The smallest complete piece: soft snow drifting over a dark gradient.
//! Mirrors the README walkthrough and is compiled by `cargo test`, so the docs can't rot.
//!
//! Render it headlessly: `cargo run -p xmas-engine --example minimal_piece`

use engine::prelude::*;

const PAL: Palette = Palette(&[0x05080f, 0x16223f, 0xe9e3d3, 0x5d8bb8, 0x0a1218]);

struct Flake {
    x: f32,
    y: f32,
    depth: f32,
}

pub struct Drift {
    size: Size,
    rng: Rng,
    noise: Noise,
    t: f32,
    flakes: Vec<Flake>,
}

impl Piece for Drift {
    fn meta() -> Meta {
        Meta {
            name: "drift",
            title: "Drift",
            tagline: "Soft snow over a dark sky",
            mode: Mode::Half,
            palette: PAL,
            triggers: &[],
            clip_offset: 0.0,
            clip_events: &[],
        }
    }

    fn new(seed: u64, size: Size) -> Self {
        let mut rng = Rng::new(seed);
        let n = (size.w * size.h / 200).max(10);
        let flakes = (0..n)
            .map(|_| Flake {
                x: rng.f32() * size.w as f32,
                y: rng.f32() * size.h as f32,
                depth: rng.f32(),
            })
            .collect();
        Drift {
            size,
            noise: Noise::new(seed),
            rng,
            t: 0.0,
            flakes,
        }
    }

    fn resize(&mut self, size: Size) {
        self.size = size;
    }

    fn update(&mut self, tk: &Tick) {
        self.t += tk.dt;
        let u = self.size.h as f32 / 160.0;
        let wind = self.noise.fbm2(self.t * 0.05, 0.0, 2) * 4.0 * u;
        let (w, h) = (self.size.w as f32, self.size.h as f32);
        for f in &mut self.flakes {
            f.y += (3.0 + 10.0 * f.depth) * u * tk.dt;
            f.x += wind * (0.3 + f.depth) * tk.dt;
            if f.y > h {
                f.y = 0.0;
                f.x = self.rng.f32() * w;
            }
            f.x = f.x.rem_euclid(w.max(1.0));
        }
    }

    fn draw(&self, c: &mut Canvas) {
        c.vgradient(&[(0.0, PAL.get(0)), (1.0, PAL.get(1))]);
        for f in &self.flakes {
            c.splat(f.x, f.y, PAL.get(2), 0.1 + 0.6 * f.depth * f.depth, true);
        }
    }
}

fn main() {
    // Headless: simulate 5 s at the fixed 60 Hz tick and print a tiny ASCII preview.
    let entry = engine::entry!(Drift, "drift@v1", "v1");
    let mut sim = engine::piece::Sim::new(&entry, 1, 40, 12, Some(Mode::Ascii));
    sim.step_to(5 * engine::piece::TICK_HZ as u64);
    let frame = sim.render().clone();
    for y in 0..frame.rows {
        let line: String = (0..frame.cols).map(|x| frame.at(x, y).ch).collect();
        println!("{line}");
    }
}
