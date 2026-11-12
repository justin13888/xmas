//! Globe v1: glossy baubles drop into a snow globe, bounce and settle in its bowl;
//! snow swirls in the liquid and slowly settles. Any key (or every ~50 s) shakes the
//! globe: baubles tumble and the snow rises again.

use engine::physics::{Body, World};
use engine::prelude::*;

const PAL: Palette = Palette(&[
    0x07070b, // 0 room
    0x8ea5bd, // 1 glass
    0xe6ebf0, // 2 snow
    0x9a302b, // 3 bauble red
    0x2f5b47, // 4 bauble green
    0xc9a052, // 5 gold
    0x3b2619, // 6 wood
]);

struct Mote {
    settled: bool,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    b: f32,
}

pub struct Globe {
    size: Size,
    rng: Rng,
    noise: Noise,
    t: f32,
    world: World,
    colors: Vec<usize>,
    to_drop: Vec<(f32, f32, usize)>,
    snow: Vec<Mote>,
    shake_t: f32,
    next_shake: f32,
    /// Globe centre and radius in px.
    gc: (f32, f32, f32),
}

impl Globe {
    fn u(&self) -> f32 {
        self.size.h as f32 / 160.0
    }

    fn geometry(size: Size) -> (f32, f32, f32) {
        let (w, h) = (size.w as f32, size.h as f32);
        let r = (w * 0.42).min(h * 0.3);
        (w * 0.5, h * 0.5, r)
    }

    fn contain(&mut self) {
        let (cx, cy, gr) = self.gc;
        for b in &mut self.world.bodies {
            let (dx, dy) = (b.x - cx, b.y - cy);
            let d = (dx * dx + dy * dy).sqrt().max(1e-4);
            let lim = gr * 0.92 - b.r;
            if d > lim {
                let (nx, ny) = (dx / d, dy / d);
                b.x = cx + nx * lim;
                b.y = cy + ny * lim;
                let vn = b.vx * nx + b.vy * ny;
                if vn > 0.0 {
                    b.vx -= (1.0 + b.restitution) * vn * nx;
                    b.vy -= (1.0 + b.restitution) * vn * ny;
                    // Rolling along the bowl.
                    b.spin = (b.vx * -ny + b.vy * nx) / b.r.max(0.1);
                }
            }
        }
    }
}

impl Piece for Globe {
    fn meta() -> Meta {
        Meta {
            name: "globe",
            title: "Snow globe",
            tagline: "Baubles settle in a snow globe; any key shakes it",
            mode: Mode::Half,
            palette: PAL,
            triggers: &["shake"],
            clip_offset: 0.0,
            clip_events: &[(8.0, "shake")],
        }
    }

    fn new(seed: u64, size: Size) -> Self {
        let mut rng = Rng::new(seed);
        let gc = Self::geometry(size);
        let (cx, cy, gr) = gc;
        let u = size.h as f32 / 160.0;
        let mut world = World::new(cx - gr * 2.0, cx + gr * 2.0, cy + gr * 2.0);
        world.gravity = 70.0 * u;
        world.damping = 0.992;
        let n = rng.range_i(4, 8) as usize;
        let to_drop = (0..n)
            .map(|i| {
                (
                    0.3 + i as f32 * rng.range(0.5, 0.9),
                    cx + rng.signed() * gr * 0.4,
                    *rng.pick(&[3usize, 3, 4, 5, 1]),
                )
            })
            .collect();
        let snow = (0..((gr * gr) / (6.0 * u * u)) as usize)
            .map(|_| {
                let a = rng.range(0.0, std::f32::consts::TAU);
                let r = rng.f32().sqrt() * gr * 0.85;
                Mote {
                    settled: false,
                    x: cx + a.cos() * r,
                    y: cy + a.sin() * r,
                    vx: 0.0,
                    vy: 0.0,
                    b: rng.range(0.3, 1.0),
                }
            })
            .collect();
        Globe {
            size,
            noise: Noise::new(seed),
            t: 0.0,
            world,
            colors: Vec::new(),
            to_drop,
            snow,
            shake_t: -100.0,
            next_shake: rng.range(40.0, 60.0),
            gc,
            rng,
        }
    }

    fn resize(&mut self, size: Size) {
        let old = self.gc;
        self.size = size;
        self.gc = Self::geometry(size);
        let k = self.gc.2 / old.2;
        let map =
            |x: f32, y: f32, g: (f32, f32, f32)| (g.0 + (x - old.0) * k, g.1 + (y - old.1) * k);
        for b in &mut self.world.bodies {
            (b.x, b.y) = map(b.x, b.y, self.gc);
            b.r *= k;
        }
        for m in &mut self.snow {
            (m.x, m.y) = map(m.x, m.y, self.gc);
        }
        for d in &mut self.to_drop {
            d.1 = self.gc.0 + (d.1 - old.0) * k;
        }
        let (cx, cy, gr) = self.gc;
        self.world.left = cx - gr * 2.0;
        self.world.right = cx + gr * 2.0;
        self.world.floor = cy + gr * 2.0;
        self.world.gravity = 70.0 * self.u();
        self.world.wake_all();
    }

    fn update(&mut self, tk: &Tick) {
        let dt = tk.dt;
        self.t += dt;
        let t = self.t;
        let u = self.u();
        let (cx, cy, gr) = self.gc;
        // Drops.
        while let Some(&(at, x, col)) = self.to_drop.first() {
            if t < at {
                break;
            }
            self.to_drop.remove(0);
            let r = self.rng.range(4.6, 6.8) * u * (gr / (40.0 * u)).clamp(0.6, 1.6);
            let mut b = Body::new(x, cy - gr * 0.8, r);
            b.restitution = 0.45;
            b.vx = self.rng.signed() * 6.0 * u;
            b.spin = self.rng.signed() * 2.0;
            self.world.bodies.push(b);
            self.colors.push(col);
        }
        if t >= self.next_shake {
            self.on_event(&Event::Shake);
        }
        // Physics in substeps for stable stacking.
        for _ in 0..2 {
            self.world.step(dt * 0.5);
            self.contain();
        }
        // Snow in liquid: heavy drag, slow sink, swirl after a shake.
        let since = t - self.shake_t;
        let swirl = if since < 0.0 {
            0.0
        } else {
            (-since / 3.0).exp()
        };
        for m in &mut self.snow {
            if m.settled {
                continue;
            }
            let (dx, dy) = ((m.x - cx) / gr, (m.y - cy) / gr);
            let curl = self.noise.simplex3(dx * 1.5, dy * 1.5, t * 0.2);
            m.vx += (-dy * 40.0 * swirl + curl * 25.0 * swirl) * u * dt;
            m.vy += (dx * 40.0 * swirl + 5.5 * (0.5 + m.b) - curl * 10.0 * swirl) * u * dt;
            m.vx *= 1.0 - 1.8 * dt;
            m.vy *= 1.0 - 1.8 * dt;
            m.x += m.vx * dt;
            m.y += m.vy * dt;
            let (ex, ey) = (m.x - cx, m.y - cy);
            let d = (ex * ex + ey * ey).sqrt();
            let lim = gr * 0.9;
            if d > lim {
                m.x = cx + ex / d * lim;
                m.y = cy + ey / d * lim;
                m.vx *= 0.3;
                m.vy *= 0.3;
                // Resting on the lower bowl: join the drift.
                if ey > gr * 0.5 && m.vx.abs() + m.vy.abs() < 6.0 * u {
                    m.settled = true;
                }
            }
        }
    }

    fn on_event(&mut self, e: &Event) {
        if matches!(e, Event::Shake | Event::Key(_) | Event::Trigger(_)) {
            self.shake_t = self.t;
            self.next_shake = self.t + self.rng.range(45.0, 70.0);
            let u = self.u();
            self.world.wake_all();
            for b in &mut self.world.bodies {
                b.vx += self.rng.signed() * 95.0 * u;
                b.vy -= self.rng.range(50.0, 130.0) * u;
                b.spin += self.rng.signed() * 6.0;
            }
            let (cx, cy, gr) = self.gc;
            for m in &mut self.snow {
                if m.settled {
                    m.settled = false;
                    m.x = cx + self.rng.signed() * gr * 0.6;
                    m.y = cy + gr * self.rng.range(0.5, 0.8);
                }
                m.vx += self.rng.signed() * 35.0 * u;
                m.vy -= self.rng.range(20.0, 60.0) * u;
            }
        }
    }

    fn draw(&self, c: &mut Canvas) {
        let u = self.u();
        let t = self.t;
        let (cx, cy, gr) = self.gc;
        c.vgradient(&[(0.0, PAL.get(0)), (1.0, PAL.get(0).lerp(PAL.get(6), 0.25))]);
        // Base: wooden plinth with a brass band.
        let by = cy + gr * 0.78;
        let bw = gr * 0.95;
        let wood = PAL.get(6);
        let mut y = by;
        while y < by + gr * 0.42 {
            let k = (y - by) / (gr * 0.42);
            let half = bw * (0.82 + 0.22 * k);
            c.hspan(y as i32, cx - half, cx + half, wood * (1.1 - 0.5 * k), 1.0);
            y += 1.0;
        }
        c.fill_rect(
            cx - bw * 0.84,
            by + gr * 0.06,
            cx + bw * 0.84,
            by + gr * 0.1,
            PAL.get(5) * 0.7,
            0.9,
        );
        // Inside: liquid tint.
        let r2 = gr * gr;
        for yy in (cy - gr) as i32..(cy + gr) as i32 {
            for xx in (cx - gr) as i32..(cx + gr) as i32 {
                let (dx, dy) = (xx as f32 + 0.5 - cx, yy as f32 + 0.5 - cy);
                let d2 = dx * dx + dy * dy;
                if d2 < r2 {
                    let rim = (d2 / r2).powi(3);
                    c.over(xx, yy, PAL.get(1) * 0.12, 0.35 + 0.4 * rim);
                }
            }
        }
        // Snow drift on the bottom of the bowl.
        let settled = self.snow.iter().filter(|m| m.settled).count() as f32;
        let settle = settled / self.snow.len().max(1) as f32;
        let drift_y = cy + gr * (0.9 - 0.14 * settle);
        for yy in drift_y as i32..(cy + gr) as i32 {
            for xx in (cx - gr) as i32..(cx + gr) as i32 {
                let (dx, dy) = (xx as f32 + 0.5 - cx, yy as f32 + 0.5 - cy);
                if dx * dx + dy * dy < r2 * 0.88 {
                    c.over(xx, yy, PAL.get(2) * 0.35, 0.7);
                }
            }
        }
        // Baubles.
        for (b, &ci) in self.world.bodies.iter().zip(&self.colors) {
            let base = PAL.get(ci);
            let (lx, ly) = (-0.45, -0.55);
            let ri = b.r.ceil() as i32 + 1;
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    let (fx, fy) = (dx as f32 + 0.5 - b.x.fract(), dy as f32 + 0.5 - b.y.fract());
                    let d = (fx * fx + fy * fy).sqrt();
                    let cov = (b.r + 0.5 - d).clamp(0.0, 1.0);
                    if cov <= 0.0 {
                        continue;
                    }
                    let (nx, ny) = (fx / b.r, fy / b.r);
                    let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
                    let diff = (nx * lx + ny * ly + nz * 0.7).max(0.0);
                    let col = base * (0.25 + 0.95 * diff);
                    c.over(b.x as i32 + dx, b.y as i32 + dy, col, cov);
                }
            }
            // Cap, rotating with the body.
            let (sa, ca) = b.angle.sin_cos();
            let (kx, ky) = (b.x + sa * b.r * 0.95, b.y - ca * b.r * 0.95);
            c.disc(kx, ky, b.r * 0.28, PAL.get(5) * 0.9, 1.0);
            // Specular glint; sparkles as the bauble turns.
            let glint = 0.6 + 0.4 * (b.angle * 3.0 + t * 0.5).sin().abs();
            c.splat(
                b.x - b.r * 0.38,
                b.y - b.r * 0.42,
                Rgb::WHITE,
                0.8 * glint,
                true,
            );
            c.glow(
                b.x - b.r * 0.38,
                b.y - b.r * 0.42,
                b.r * 0.6,
                Rgb::WHITE,
                0.15 * glint,
            );
        }
        // Snow motes.
        for m in self.snow.iter().filter(|m| !m.settled) {
            c.splat(m.x, m.y, PAL.get(2), 0.25 + 0.45 * m.b, true);
        }
        // Glass: rim and a curved highlight.
        let steps = (gr * 8.0) as usize;
        for i in 0..steps {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            let (x, y) = (cx + a.cos() * gr, cy + a.sin() * gr);
            if y < by + 1.0 {
                c.splat(x, y, PAL.get(1), 0.18, true);
            }
            let hl = ((a - 3.8).abs() < 0.6) as i32 as f32;
            if hl > 0.0 {
                let k = 1.0 - (a - 3.8).abs() / 0.6;
                c.splat(
                    cx + a.cos() * gr * 0.84,
                    cy + a.sin() * gr * 0.84,
                    Rgb::WHITE,
                    0.25 * k,
                    true,
                );
            }
        }
        c.bloom(0.45, (1.5 * u).max(1.0) as usize, 0.3);
        let fade = ease::smoothstep(0.0, 1.0, t);
        if fade < 1.0 {
            c.scale(fade);
        }
    }
}
