//! Snowflake v1: a six-fold crystal grown with Reiter's local cellular model
//! (C. Reiter, "A local cellular model for snow crystal growth", 2005) on a hex grid.
//! It grows for ~14 s while slowly turning, holds, melts, and the next flake begins
//! with new physical parameters (β vapour density, γ vapour addition, α diffusion).
//!
//! The CA runs at a fixed resolution (hex radius [`R`]) independent of the terminal,
//! so resizing never disturbs the simulation; rendering supersamples pixel → hex.

use engine::prelude::*;

const PAL: Palette = Palette(&[
    0x04060c, // 0 night
    0x10203a, // 1 deep blue
    0x5d8bb8, // 2 ice blue
    0xb7d3ea, // 3 pale ice
    0xf0f5f9, // 4 new ice / white
]);

/// Hex grid radius in cells.
pub const R: i32 = 80;
/// Padded row stride: one ring of padding means neighbour offsets never leave the array.
const S: i32 = 2 * R + 3;
const SQ3: f32 = 1.732_050_8;
/// Neighbour index offsets in the padded (q, r) layout.
const NB: [isize; 6] = [
    S as isize,
    -(S as isize),
    1,
    -1,
    S as isize - 1,
    -(S as isize) + 1,
];

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub alpha: f32,
    pub beta: f32,
    pub gamma: f32,
}

/// Reiter CA state. Public so the Zig spike can compare against it.
pub struct Crystal {
    pub p: Params,
    pub s: Vec<f32>,
    u: Vec<f32>,
    next: Vec<f32>,
    /// CA step at which each cell froze (u32::MAX = never).
    pub frozen_at: Vec<u32>,
    pub steps: u32,
    /// Max hex distance of a frozen cell.
    pub radius: i32,
    /// Every in-hex cell as (index, distance), sorted by distance from the centre.
    order: Vec<(u32, u8)>,
    /// Frozen or next to a frozen cell. Maintained incrementally as cells freeze.
    receptive: Vec<bool>,
}

#[inline]
pub fn idx(q: i32, r: i32) -> usize {
    ((q + R + 1) * S + (r + R + 1)) as usize
}

#[inline]
pub fn inside(q: i32, r: i32) -> bool {
    q.abs() <= R && r.abs() <= R && (q + r).abs() <= R
}

#[inline]
fn hex_dist(q: i32, r: i32) -> i32 {
    (q.abs() + r.abs() + (q + r).abs()) / 2
}

impl Crystal {
    pub fn new(p: Params) -> Self {
        let n = (S * S) as usize;
        let mut order = Vec::new();
        for q in -R..=R {
            for r in -R..=R {
                if inside(q, r) {
                    order.push((idx(q, r) as u32, hex_dist(q, r) as u8));
                }
            }
        }
        order.sort_by_key(|&(i, d)| (d, i));
        let mut c = Crystal {
            p,
            // Everything (padding included) starts at background density β.
            s: vec![p.beta; n],
            u: vec![p.beta; n],
            next: vec![0.0; n],
            frozen_at: vec![u32::MAX; n],
            steps: 0,
            radius: 0,
            order,
            receptive: vec![false; n],
        };
        c.s[idx(0, 0)] = 1.0;
        c.frozen_at[idx(0, 0)] = 0;
        c.mark(idx(0, 0));
        c
    }

    fn mark(&mut self, i: usize) {
        self.receptive[i] = true;
        for o in NB {
            self.receptive[(i as isize + o) as usize] = true;
        }
    }

    /// One Reiter step over the active disc (frozen radius + margin). Cells beyond it
    /// keep u = s = β (far-field boundary), exactly like the grid edge.
    pub fn step(&mut self) {
        let lim = (self.radius + 24).min(R) as u8;
        let active = self.order.partition_point(|&(_, d)| d <= lim);
        let Params { alpha, gamma, beta } = self.p;
        let (s, u, next) = (&self.s, &mut self.u, &mut self.next);
        // 1. Split into diffusing (u) and fixed (next = v) parts.
        for &(i, _) in &self.order[..active] {
            let i = i as usize;
            if self.receptive[i] {
                u[i] = 0.0;
                next[i] = s[i] + gamma;
            } else {
                u[i] = s[i];
                next[i] = 0.0;
            }
        }
        // 2. Diffuse u (reads only u, writes next).
        for &(i, d) in &self.order[..active] {
            let i = i as usize;
            if d as i32 == R {
                next[i] = beta;
                continue;
            }
            let mut sum = 0.0;
            for o in NB {
                sum += u[(i as isize + o) as usize];
            }
            let ui = u[i];
            next[i] += ui + alpha * 0.5 * (sum / 6.0 - ui);
        }
        self.steps += 1;
        // 3. Commit and record freezes.
        for &(i, d) in &self.order[..active] {
            let i = i as usize;
            let v = self.next[i];
            if v >= 1.0 && self.frozen_at[i] == u32::MAX {
                self.frozen_at[i] = self.steps;
                self.radius = self.radius.max(d as i32);
                self.receptive[i] = true;
                for o in NB {
                    self.receptive[(i as isize + o) as usize] = true;
                }
            }
            self.s[i] = v;
        }
        // Cells just outside the active disc must look like far field to the next step.
        for &(i, _) in &self.order[active..(active + 6 * (lim as usize + 1)).min(self.order.len())]
        {
            self.u[i as usize] = beta;
        }
    }

    pub fn is_frozen(&self, q: i32, r: i32) -> bool {
        inside(q, r) && self.frozen_at[idx(q, r)] != u32::MAX
    }
}

struct Mote {
    x: f32,
    y: f32,
    r: f32,
    vx: f32,
    vy: f32,
    b: f32,
}

pub struct Snowflake {
    size: Size,
    rng: Rng,
    t: f32,
    crystal: Crystal,
    tl: Timeline,
    angle: f32,
    spin: f32,
    motes: Vec<Mote>,
    melt: f32,
}

/// Curated starting points (from Reiter's figures), jittered per flake.
const PRESETS: [(f32, f32, f32); 8] = [
    (1.0, 0.50, 0.01),   // broad sectored plate
    (1.0, 0.80, 0.002),  // broad fern arms
    (1.0, 0.40, 0.001),  // stellar dendrite
    (1.0, 0.35, 0.001),  // fern-like dendrite
    (1.0, 0.30, 0.0001), // sparse dendrite
    (2.0, 0.40, 0.0001), // thin arms
    (1.0, 0.65, 0.0001), // sectored plate
    (1.4, 0.50, 0.002),  // broad branches
];

const GROW_MAX: f32 = 22.0;
const HOLD: f32 = 5.0;
const MELT: f32 = 4.0;
const GAP: f32 = 1.5;

impl Snowflake {
    fn new_params(rng: &mut Rng) -> Params {
        let (a, b, g) = *rng.pick(&PRESETS);
        Params {
            alpha: a * rng.range(0.9, 1.1),
            beta: b * rng.range(0.97, 1.03),
            gamma: g * rng.range(0.7, 1.3),
        }
    }

    fn scale(&self) -> f32 {
        // Pixels per crystal unit: a hex at distance R sits at 1.5R units; fill 92% of the short side.
        let m = (self.size.w as f32).min(self.size.h as f32);
        m * 0.46 / (R as f32 * 1.5)
    }

    /// Target crystal radius (cells) over the growth phase: fast start, gentle finish.
    fn target_radius(t: f32) -> i32 {
        (R as f32 * 0.9 * ease::out_quad(t / 14.0)) as i32 + 2
    }
}

impl Piece for Snowflake {
    fn meta() -> Meta {
        Meta {
            name: "snowflake",
            title: "Growing snowflake",
            tagline: "A six-fold crystal grown from a physical model, never the same twice",
            mode: Mode::Braille,
            palette: PAL,
            triggers: &[],
            clip_offset: 0.0,
            clip_events: &[],
        }
    }

    fn new(seed: u64, size: Size) -> Self {
        let mut rng = Rng::new(seed);
        let p = Self::new_params(&mut rng);
        let motes = (0..14)
            .map(|_| Mote {
                x: rng.f32(),
                y: rng.f32(),
                r: rng.range(0.02, 0.07),
                vx: rng.range(-0.004, 0.004),
                vy: rng.range(0.003, 0.012),
                b: rng.range(0.02, 0.06),
            })
            .collect();
        Snowflake {
            size,
            t: 0.0,
            crystal: Crystal::new(p),
            tl: Timeline::new(
                &[
                    ("grow", GROW_MAX),
                    ("hold", HOLD),
                    ("melt", MELT),
                    ("gap", GAP),
                ],
                true,
            ),
            angle: rng.range(0.0, std::f32::consts::FRAC_PI_3),
            spin: rng.range(0.02, 0.05) * if rng.chance(0.5) { 1.0 } else { -1.0 },
            motes,
            melt: 0.0,
            rng,
        }
    }

    fn resize(&mut self, size: Size) {
        self.size = size;
    }

    fn update(&mut self, tk: &Tick) {
        let dt = tk.dt;
        self.t += dt;
        self.angle += self.spin * dt;
        let was = self.tl.at().name;
        self.tl.advance(dt);
        let at = self.tl.at();
        if at.name == "grow" && was == "gap" {
            let p = Self::new_params(&mut self.rng);
            self.crystal = Crystal::new(p);
            self.melt = 0.0;
        }
        match at.name {
            "grow" => {
                let target = Self::target_radius(at.secs);
                let mut n = 0;
                while self.crystal.radius < target && n < 24 {
                    self.crystal.step();
                    n += 1;
                }
                if self.crystal.radius >= (R as f32 * 0.9) as i32 {
                    self.tl.jump("hold");
                }
            }
            "melt" => self.melt = ease::in_out_sine(at.t),
            _ => {}
        }
        for m in &mut self.motes {
            m.x = (m.x + m.vx * dt + 1.0).fract();
            m.y = (m.y + m.vy * dt + 1.0).fract();
        }
    }

    fn draw(&self, c: &mut Canvas) {
        let (w, h) = (c.fw(), c.fh());
        c.vgradient(&[
            (0.0, PAL.get(0)),
            (0.6, PAL.get(1).lerp(PAL.get(0), 0.55)),
            (1.0, PAL.get(0)),
        ]);
        let m = w.min(h);
        for mo in &self.motes {
            c.glow(mo.x * w, mo.y * h, mo.r * m, PAL.get(2), mo.b);
        }

        let cr = &self.crystal;
        let (cx, cy) = (w * 0.5, h * 0.5);
        let sc = self.scale();
        let (sa, ca) = self.angle.sin_cos();
        let now = cr.steps.max(1) as f32;
        let ext = (cr.radius as f32 + 2.0) * sc * 1.5;
        let melt = self.melt;
        let gap = self.tl.is("gap");
        if gap {
            return;
        }
        let deep = PAL.get(2);
        let pale = PAL.get(3);
        let white = PAL.get(4);
        let x0 = (cx - ext).max(0.0) as i32;
        let x1 = (cx + ext).min(w) as i32;
        let y0 = (cy - ext).max(0.0) as i32;
        let y1 = (cy + ext).min(h) as i32;
        // Two diagonal sub-samples: enough AA for pixel-sized hexes, half the cost of four.
        // While melting, draw into a layer that softens (blur) and fades.
        let mut layer = if melt > 0.0 {
            let mut l = Canvas::new(c.w(), c.h());
            l.clear_transparent();
            Some(l)
        } else {
            None
        };
        let target: &mut Canvas = match layer.as_mut() {
            Some(l) => l,
            None => c,
        };
        const SS: [(f32, f32); 2] = [(0.25, 0.3), (0.75, 0.7)];
        const W: f32 = 1.0 / SS.len() as f32;
        for py in y0..y1 {
            // Only the disc the crystal can occupy (skip the bounding-box corners).
            let dyc = py as f32 + 0.5 - cy;
            let half = (ext * ext - dyc * dyc).max(0.0).sqrt();
            let (rx0, rx1) = (
                ((cx - half).floor() as i32).max(x0),
                ((cx + half).ceil() as i32).min(x1),
            );
            for px in rx0..rx1 {
                let mut acc = Rgb::BLACK;
                let mut cov = 0.0;
                for (ox, oy) in SS {
                    // Rotate into crystal space, then pixel → axial hex (pointy-top).
                    let dx = px as f32 + ox - cx;
                    let dy = py as f32 + oy - cy;
                    let x = (dx * ca + dy * sa) / sc;
                    let y = (-dx * sa + dy * ca) / sc;
                    let qf = (SQ3 / 3.0 * x - y / 3.0) / (SQ3 * 0.5);
                    let rf = (2.0 / 3.0 * y) / (SQ3 * 0.5);
                    let (q, r) = hex_round(qf, rf);
                    if !inside(q, r) {
                        continue;
                    }
                    let i = idx(q, r);
                    let fa = cr.frozen_at[i];
                    if fa == u32::MAX {
                        continue;
                    }
                    // Melting eats the crystal from its newest (outer) ice inward.
                    let age = 1.0 - fa as f32 / now; // 0 = newest, 1 = oldest
                    if melt > 0.0 && age < melt * 0.3 {
                        continue;
                    }
                    let rings = 0.88 + 0.12 * (fa as f32 * 0.045).cos();
                    let mass = (cr.s[i] - 1.0).clamp(0.0, 1.0);
                    let col = if age < 0.25 {
                        white.lerp(pale, age / 0.25)
                    } else {
                        // ≈ x^0.7 without powf (hot path).
                        let x = (age - 0.25) / 0.75;
                        pale.lerp(deep, x * (1.6 - 0.6 * x))
                    };
                    acc += col * (rings * (0.75 + 0.5 * mass));
                    cov += W;
                }
                if cov > 0.0 {
                    target.over(px, py, acc * (W / cov), cov * 0.95);
                }
            }
        }
        if let Some(sharp) = layer {
            // Continuous softening: cross-fade sharp → one fixed-radius blurred copy
            // (stepping the blur radius would pop whole regions of braille dots).
            let mut soft = sharp.clone();
            soft.blur((m / 60.0).round().max(1.0) as usize, 2);
            let fade = 1.0 - ease::in_quad(melt);
            let k = ease::smoothstep(0.0, 0.6, melt);
            c.composite(&sharp, fade * (1.0 - k));
            c.composite(&soft, fade * k);
        }
        // Soft halo grows with the crystal.
        let halo = (cr.radius as f32 / R as f32) * (1.0 - melt);
        c.glow(cx, cy, ext * 1.3, PAL.get(2), 0.05 * halo);
        c.bloom(0.35, (m / 90.0).max(1.0) as usize, 0.35);
    }
}

/// Round fractional axial coordinates to the nearest hex.
fn hex_round(q: f32, r: f32) -> (i32, i32) {
    // Inline round-half-up: `f32::round` is a libm call on baseline x86_64 (hot path).
    #[inline(always)]
    fn rnd(x: f32) -> f32 {
        let y = x + 0.5;
        let t = y as i32 as f32;
        if t > y { t - 1.0 } else { t }
    }
    let s = -q - r;
    let (mut rq, mut rr, rs) = (rnd(q), rnd(r), rnd(s));
    let (dq, dr, ds) = ((rq - q).abs(), (rr - r).abs(), (rs - s).abs());
    if dq > dr && dq > ds {
        rq = -rr - rs;
    } else if dr > ds {
        rr = -rq - rs;
    }
    (rq as i32, rr as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crystal_grows_with_six_fold_symmetry() {
        let mut c = Crystal::new(Params {
            alpha: 1.0,
            beta: 0.4,
            gamma: 0.001,
        });
        for _ in 0..400 {
            c.step();
        }
        assert!(c.radius > 3, "radius {}", c.radius);
        // Rotating a frozen cell by 60° lands on a frozen cell.
        let mut checked = 0;
        for q in -R..=R {
            for r in -R..=R {
                if c.is_frozen(q, r) {
                    let (q2, r2) = (-r, q + r);
                    assert!(c.is_frozen(q2, r2), "({q},{r}) vs ({q2},{r2})");
                    checked += 1;
                }
            }
        }
        assert!(checked > 6);
    }
}
