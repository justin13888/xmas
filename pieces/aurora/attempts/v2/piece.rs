//! Aurora v2 = v1 + the village folded in: about half of all seeds show a small
//! hamlet in the foreground (cabins whose windows light during the arc, chimney smoke
//! bending in the same wind as the snow) instead of a plain pine line.
//!
//! Aurora v1: layered aurora curtains over a pine skyline, moon, stars and three
//! depth layers of wind-blown snow. Arc: the night fades in, the aurora gathers and
//! surges along its length (~4–9 s). Idle: slow breathing, occasional surges, gusts,
//! and rare events (shooting star, a sleigh crossing the moon).

use engine::prelude::*;

const PAL: Palette = Palette(&[
    0x05080f, // 0 night
    0x16223f, // 1 horizon blue
    0x58c99a, // 2 aurora green
    0x7b6aa8, // 3 aurora violet (ray tops)
    0xe9e3d3, // 4 moon / snow cream
    0x0a1218, // 5 pine
    0xefb15c, // 6 window warm
]);

struct Cabin {
    x: f32,
    w: f32,
    h: f32,
    roof: f32,
    chimney: Option<f32>,
    /// (x fraction, y fraction, lights-on time).
    windows: Vec<(f32, f32, f32)>,
}

struct Puff {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    r: f32,
}

struct Star {
    x: f32,
    y: f32,
    b: f32,
    phase: f32,
}

struct Tree {
    x: f32,
    h: f32,
    w: f32,
    tiers: f32,
    lean: f32,
}

struct Flake {
    x: f32,
    y: f32,
    depth: f32,
    phase: f32,
    freq: f32,
}

struct Ribbon {
    base: f32,
    slant: f32,
    amp: f32,
    height: f32,
    gain: f32,
    seed: f32,
    drift: f32,
}

struct Meteor {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    dur: f32,
}

struct Sleigh {
    age: f32,
    dur: f32,
    dir: f32,
}

pub struct Aurora {
    size: Size,
    rng: Rng,
    noise: Noise,
    t: f32,
    stars: Vec<Star>,
    far: Vec<Tree>,
    near: Vec<Tree>,
    flakes: Vec<Flake>,
    ribbons: Vec<Ribbon>,
    moon: (f32, f32, f32), // x frac, y frac, phase -1..1
    wind: f32,
    gust: f32,
    gust_t: f32,
    next_gust: f32,
    surge_t: f32,
    next_surge: f32,
    meteor: Option<Meteor>,
    next_meteor: f32,
    sleigh: Option<Sleigh>,
    next_sleigh: f32,
    hue_shift: f32,
    hamlet: bool,
    cabins: Vec<Cabin>,
    puffs: Pool<Puff>,
}

impl Aurora {
    fn u(&self) -> f32 {
        self.size.h as f32 / 160.0
    }

    fn layout(&mut self) {
        let (w, h) = (self.size.w as f32, self.size.h as f32);
        let u = self.u();
        let mut rng = Rng::new(self.rng.clone().next_u64() ^ 0x5eed);
        // Stars: density per area, biased to the upper sky.
        // Density per pixel (not per unit): flakes and stars never go below one pixel.
        let n = ((w * h) / 160.0).clamp(15.0, 1500.0) as usize;
        self.stars = (0..n)
            .map(|_| Star {
                x: rng.f32(),
                y: rng.f32().powf(1.4) * 0.72,
                b: rng.f32().powi(5) * 0.85 + 0.05,
                phase: rng.range(0.0, 100.0),
            })
            .collect();
        // Two tree layers across the full width.
        let mk = |rng: &mut Rng, spacing: f32, hmin: f32, hmax: f32| {
            let mut v = Vec::new();
            let mut x = -spacing;
            while x < w + spacing {
                v.push(Tree {
                    x,
                    h: rng.range(hmin, hmax) * h,
                    w: 0.0,
                    tiers: rng.range(3.0, 5.5),
                    lean: rng.signed() * 0.04,
                });
                x += spacing * rng.range(0.5, 1.3);
            }
            for t in &mut v {
                t.w = t.h * rng.range(0.26, 0.34);
            }
            v
        };
        self.far = mk(&mut rng, 4.0 * u, 0.05, 0.11);
        self.near = mk(&mut rng, 9.0 * u, 0.10, 0.22);
        // Hamlet: a few cabins on the near ground; pines make way for them.
        self.cabins.clear();
        if self.hamlet {
            let n = ((w / (26.0 * u)) as i64).clamp(2, 7);
            let n = rng.range_i(n.max(3) - 1, n + 1);
            let mut xs: Vec<f32> = Vec::new();
            let mut tries = 0;
            while (xs.len() as i64) < n && tries < 200 {
                tries += 1;
                let x = rng.range(0.06, 0.94) * w;
                if xs.iter().all(|&o| (o - x).abs() > 16.0 * u) {
                    xs.push(x);
                }
            }
            for x in xs {
                let cw = rng.range(9.0, 15.0) * u;
                let tall = rng.chance(0.25);
                let ch = cw
                    * if tall {
                        rng.range(0.8, 0.95)
                    } else {
                        rng.range(0.5, 0.68)
                    };
                let nwin = rng.range_i(1, 4);
                self.cabins.push(Cabin {
                    x,
                    w: cw,
                    h: ch,
                    roof: cw * rng.range(0.32, 0.45),
                    chimney: rng.chance(0.8).then(|| rng.range(0.15, 0.8)),
                    windows: (0..nwin)
                        .map(|i| {
                            (
                                (i as f32 + 0.5) / nwin as f32,
                                rng.range(0.38, 0.6),
                                rng.range(1.5, 8.0),
                            )
                        })
                        .collect(),
                });
            }
            let cabins = &self.cabins;
            self.near.retain(|t| {
                cabins
                    .iter()
                    .all(|c| (c.x - t.x).abs() > c.w * 0.5 + t.w * 0.3)
            });
        }
        // Snow: count scales with area.
        let n = ((w * h) / 280.0).clamp(15.0, 1500.0) as usize;
        if self.flakes.len() != n {
            self.flakes = (0..n)
                .map(|_| Flake {
                    x: rng.f32() * w,
                    y: rng.f32() * h,
                    depth: rng.f32().powf(2.2),
                    phase: rng.range(0.0, std::f32::consts::TAU),
                    freq: rng.range(0.4, 1.3),
                })
                .collect();
        }
    }

    fn ground_y(&self) -> f32 {
        self.size.h as f32 * 0.9
    }

    /// Aurora power envelope: gathers over the first seconds, then breathes.
    fn power(&self) -> f32 {
        let t = self.t;
        let intro = ease::smoothstep(0.5, 7.0, t);
        let breathe = 0.68 + 0.22 * self.noise.fbm2(t * 0.02, 3.3, 2);
        lerp(0.1, 0.8, intro) * lerp(1.0, breathe / 0.8, ease::smoothstep(10.0, 25.0, t))
    }

    fn surge_at(&self, xn: f32) -> f32 {
        // A brightening wave travelling along the ribbon over ~5 s.
        let st = self.t - self.surge_t;
        if !(0.0..6.0).contains(&st) {
            return 0.0;
        }
        let front = -0.3 + st / 5.0 * (self.size.aspect() + 0.6);
        let d = (xn - front) / 0.3;
        1.2 * (-d * d).exp() * ease::bump(st / 6.0)
    }
}

impl Piece for Aurora {
    fn meta() -> Meta {
        Meta {
            name: "aurora",
            title: "Aurora",
            tagline: "Northern lights over a snowy ridge; a hamlet keeps its windows lit",
            mode: Mode::Half,
            palette: PAL,
            triggers: &["shooting_star", "sleigh", "surge", "gust"],
            clip_offset: 0.0,
            clip_events: &[(8.5, "shooting_star")],
        }
    }

    fn new(seed: u64, size: Size) -> Self {
        let mut rng = Rng::new(seed);
        let noise = Noise::new(seed);
        let ribbons = (0..3)
            .map(|i| Ribbon {
                base: rng.range(0.30, 0.48) + i as f32 * 0.05,
                amp: rng.range(0.08, 0.16),
                slant: rng.range(-0.25, 0.25),
                height: rng.range(0.10, 0.22) * (1.0 - i as f32 * 0.2),
                gain: [1.0, 0.6, 0.4][i] * rng.range(0.8, 1.1),
                seed: rng.range(0.0, 50.0),
                drift: rng.range(0.6, 1.4) * if rng.chance(0.5) { 1.0 } else { -1.0 },
            })
            .collect();
        let moon = (
            if rng.chance(0.5) {
                rng.range(0.15, 0.35)
            } else {
                rng.range(0.65, 0.85)
            },
            rng.range(0.10, 0.20),
            rng.range(-0.8, 0.9),
        );
        let mut a = Aurora {
            size,
            noise,
            t: 0.0,
            stars: Vec::new(),
            far: Vec::new(),
            near: Vec::new(),
            flakes: Vec::new(),
            ribbons,
            moon,
            wind: 0.0,
            gust: 0.0,
            gust_t: -100.0,
            next_gust: rng.range(15.0, 40.0),
            surge_t: 3.8,
            next_surge: rng.range(40.0, 90.0),
            meteor: None,
            next_meteor: rng.exp(150.0) + 20.0,
            sleigh: None,
            next_sleigh: rng.exp(420.0) + 90.0,
            hue_shift: rng.range(-0.15, 0.15),
            hamlet: rng.chance(0.5),
            cabins: Vec::new(),
            puffs: Pool::new(600),
            rng,
        };
        a.layout();
        a
    }

    fn resize(&mut self, size: Size) {
        let (ow, oh) = (self.size.w as f32, self.size.h as f32);
        self.size = size;
        for f in &mut self.flakes {
            f.x = f.x / ow * size.w as f32;
            f.y = f.y / oh * size.h as f32;
        }
        self.layout();
    }

    fn update(&mut self, tk: &Tick) {
        let dt = tk.dt;
        self.t += dt;
        let t = self.t;
        let u = self.u();
        let (w, h) = (self.size.w as f32, self.size.h as f32);

        // Wind: slow noise plus occasional gusts.
        if t >= self.next_gust {
            self.gust_t = t;
            self.next_gust = t + self.rng.range(25.0, 70.0);
        }
        let g = ease::Envelope {
            attack: 2.5,
            hold: 2.0,
            release: 4.0,
        }
        .at(t - self.gust_t);
        self.gust = g;
        self.wind = (2.0 + 3.0 * self.noise.fbm2(t * 0.05, 7.7, 2)) * u + g * 14.0 * u;

        if t >= self.next_surge {
            self.surge_t = t;
            self.next_surge = t + self.rng.range(40.0, 100.0);
        }

        let ground = self.ground_y();
        for f in &mut self.flakes {
            let d = f.depth;
            let fall = (3.0 + 11.0 * d) * u;
            let wob = (t * f.freq + f.phase).sin() * (1.0 + 2.0 * d) * u;
            f.x += (self.wind * (0.35 + 0.9 * d) + wob) * dt;
            f.y += fall * dt;
            let floor = ground + d * (h - ground);
            if f.y > floor {
                f.y = -2.0;
                f.x = self.rng.f32() * w;
            }
            if f.x > w + 2.0 {
                f.x -= w + 4.0;
            } else if f.x < -2.0 {
                f.x += w + 4.0;
            }
        }

        // Chimney smoke, carried by the same wind as the snow.
        let ground = self.ground_y();
        for c in &self.cabins {
            if let Some(cx) = c.chimney
                && self.rng.chance(dt * 1.1 * ease::smoothstep(0.5, 4.0, t))
            {
                let x = c.x - c.w * 0.5 + cx * c.w;
                let top = ground + 3.0 * u - c.h;
                self.puffs.spawn(Puff {
                    x,
                    y: top - c.roof * (1.0 - (cx - 0.5).abs() * 2.0) - 1.5 * u,
                    vx: 0.0,
                    vy: -self.rng.range(4.0, 6.0) * u,
                    age: 0.0,
                    life: self.rng.range(4.0, 7.0),
                    r: self.rng.range(1.0, 1.4) * u,
                });
            }
        }
        let wind = self.wind;
        let noise = &self.noise;
        self.puffs.update(|p| {
            p.age += dt;
            p.vx +=
                (wind * 0.8 - p.vx) * 0.6 * dt + noise.simplex2(p.x * 0.1, t * 0.3) * 2.0 * u * dt;
            p.vy *= 1.0 - 0.15 * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.age < p.life
        });
        // Rare events.
        if t >= self.next_meteor && self.meteor.is_none() {
            self.on_event(&Event::Trigger("shooting_star".into()));
        }
        if t >= self.next_sleigh && self.sleigh.is_none() {
            self.on_event(&Event::Trigger("sleigh".into()));
        }
        if let Some(m) = &mut self.meteor {
            m.age += dt;
            m.x += m.vx * dt;
            m.y += m.vy * dt;
            if m.age > m.dur {
                self.meteor = None;
            }
        }
        if let Some(s) = &mut self.sleigh {
            s.age += dt;
            if s.age > s.dur {
                self.sleigh = None;
            }
        }
    }

    fn on_event(&mut self, e: &Event) {
        let t = self.t;
        let u = self.u();
        let (w, h) = (self.size.w as f32, self.size.h as f32);
        match e {
            Event::Trigger(n) if n == "shooting_star" => {
                let dir = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
                let speed = self.rng.range(70.0, 100.0) * u;
                let ang = self.rng.range(0.25, 0.5);
                self.meteor = Some(Meteor {
                    x: w * self.rng.range(0.2, 0.8),
                    y: h * self.rng.range(0.05, 0.25),
                    vx: dir * speed * ang.cos(),
                    vy: speed * ang.sin(),
                    age: 0.0,
                    dur: self.rng.range(0.7, 1.1),
                });
                self.next_meteor = t + self.rng.exp(150.0) + 30.0;
            }
            Event::Trigger(n) if n == "sleigh" => {
                self.sleigh = Some(Sleigh {
                    age: 0.0,
                    dur: 12.0,
                    dir: if self.rng.chance(0.5) { 1.0 } else { -1.0 },
                });
                self.next_sleigh = t + self.rng.exp(420.0) + 180.0;
            }
            Event::Trigger(n) if n == "surge" => self.surge_t = t,
            Event::Trigger(n) if n == "gust" => self.gust_t = t,
            Event::Shake | Event::Key(_) => self.gust_t = t,
            _ => {}
        }
    }

    fn draw(&self, c: &mut Canvas) {
        let (w, h) = (c.fw(), c.fh());
        let u = self.u();
        let t = self.t;
        let intro = ease::smoothstep(0.0, 2.5, t);
        let ground = self.ground_y();

        // Sky.
        c.vgradient(&[
            (0.0, PAL.get(0)),
            (0.55, PAL.get(0).mix_ok(PAL.get(1), 0.45)),
            (0.9, PAL.get(1)),
            (1.0, PAL.get(1)),
        ]);

        // Stars.
        let star = PAL.get(4);
        for (i, s) in self.stars.iter().enumerate() {
            let tw = 0.7 + 0.3 * self.noise.simplex2(i as f32 * 3.17, t * 0.35 + s.phase);
            let b = s.b * tw * intro;
            c.splat(s.x * w, s.y * h, star, b, true);
            if s.b > 0.6 {
                c.glow(s.x * w, s.y * h, 2.5 * u, star, 0.05 * b);
            }
        }

        // Moon with halo and phase.
        let (mx, my, ph) = (self.moon.0 * w, self.moon.1 * h, self.moon.2);
        let mr = 0.04 * h;
        let moonc = PAL.get(4);
        c.glow(mx, my, mr * 6.0, PAL.get(1), 0.25 * intro);
        c.glow(mx, my, mr * 3.0, moonc, 0.06 * intro);
        let r0 = (mr + 1.0) as i32;
        for dy in -r0..=r0 {
            for dx in -r0..=r0 {
                let (fx, fy) = (
                    dx as f32 + 0.5 - (mx - mx.floor()),
                    dy as f32 + 0.5 - (my - my.floor()),
                );
                let d = (fx * fx + fy * fy).sqrt();
                let cov = (mr + 0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                // Terminator: lit where x / half-chord > phase.
                let half = (mr * mr - fy * fy).max(0.01).sqrt();
                let lit = ease::smoothstep(ph - 0.15, ph + 0.15, fx / half);
                let col = PAL
                    .get(0)
                    .lerp(PAL.get(1), 0.6)
                    .lerp(moonc, 0.04 + 0.96 * lit);
                c.over(mx as i32 + dx, my as i32 + dy, col, cov * intro);
            }
        }

        // Aurora: additive curtains into a layer, softened, then added.
        let mut layer = Canvas::new(c.w(), c.h());
        let p = self.power();
        let green = PAL.get(2);
        let violet = PAL.get(3);
        for (ri, r) in self.ribbons.iter().enumerate() {
            let rs = r.seed;
            for x in 0..c.w() {
                let xn = x as f32 / h;
                let tt = t * 0.03 * r.drift;
                let warp = self.noise.warp2(xn * 1.1 + rs, rs * 0.3, tt, 0.8, 3);
                let yb = (r.base + r.slant * (xn - 0.5 * self.size.aspect()) + r.amp * warp) * h;
                let folds = ease::smoothstep(
                    -0.35,
                    0.55,
                    self.noise.fbm3(xn * 2.2 + rs, 3.0 + ri as f32, t * 0.04, 3),
                );
                let surge = self.surge_at(xn);
                let inten = r.gain * p * folds * (1.0 + surge);
                if inten < 0.01 {
                    continue;
                }
                let ray = (0.5 + 0.5 * self.noise.simplex2(xn * 26.0 + rs, t * 0.12 + rs)).powi(2);
                let hpx = r.height * h * (0.35 + 1.1 * ray) * (1.0 + 0.6 * surge);
                let top = (yb - hpx * 3.0).max(0.0) as i32;
                let bot = (yb + 4.0 * u).min(h) as i32;
                for y in top..bot {
                    let d = yb - y as f32;
                    let f = if d < 0.0 {
                        (d / (1.3 * u)).exp()
                    } else {
                        // Curtain body plus a crisp bright lower edge.
                        (1.0 - (-(d + 0.6 * u) / (1.2 * u)).exp()) * (-d / hpx).exp()
                            + 0.8 * (-d / (1.6 * u)).exp()
                    };
                    let k = inten * f * 0.44;
                    if k < 0.003 {
                        continue;
                    }
                    let mixf = (d / (hpx * 1.4) + self.hue_shift).clamp(0.0, 1.0);
                    let col = green.mix_ok(violet, ease::smoothstep(0.2, 1.0, mixf));
                    layer.add(x as i32, y, col, k);
                }
            }
        }
        c.composite_add(&layer, 1.0);

        // Shooting star.
        if let Some(m) = &self.meteor {
            let a = ease::bump(m.age / m.dur) * 0.9;
            let len = 14.0 * u;
            let sp = (m.vx * m.vx + m.vy * m.vy).sqrt();
            let (ux, uy) = (m.vx / sp, m.vy / sp);
            let n = (len * 2.0) as usize;
            for i in 0..n {
                let k = i as f32 / n as f32;
                c.splat(
                    m.x - ux * len * k,
                    m.y - uy * len * k,
                    star,
                    a * (1.0 - k).powi(2),
                    true,
                );
            }
            c.glow(m.x, m.y, 2.0 * u, star, a * 0.3);
        }

        // How much the aurora lights the world right now (surge = whole-scene lift).
        let glow = p * (1.0 + 1.5 * self.surge_at(0.5 * self.size.aspect()));
        // Distant snowy mountains, faintly lit by the aurora.
        let ridge_base = ground - 0.10 * h;
        let ridge_lit = PAL.get(1).mix_ok(PAL.get(4), 0.10) + green * (0.04 * glow);
        for x in 0..c.w() {
            let xn = x as f32 / h;
            let n = 1.0 - self.noise.fbm2(xn * 2.2 + 40.0, 9.1, 4).abs();
            let peak = ridge_base - (0.02 + 0.08 * n * n) * h;
            for y in peak.floor() as i32..ground as i32 {
                let k = ((y as f32 - peak) / (ground - peak)).clamp(0.0, 1.0);
                let cov = (y as f32 + 1.0 - peak).clamp(0.0, 1.0);
                c.over(
                    x as i32,
                    y,
                    ridge_lit.lerp(PAL.get(1), 0.3 + 0.7 * k),
                    cov * 0.9,
                );
            }
        }
        // Far ridge of trees (atmospheric blue), then near trees.
        let far_col = PAL.get(1).mix_ok(PAL.get(5), 0.55);
        draw_trees(c, &self.far, ground - 2.0 * u, far_col, 1.0, 0.0, u);
        // Ground snow, faintly lit by sky.
        let snow_lo = PAL.get(1).mix_ok(PAL.get(4), 0.12);
        for y in ground as i32..h as i32 {
            let k = (y as f32 - ground) / (h - ground).max(1.0);
            c.hspan(y, 0.0, w, snow_lo.lerp(PAL.get(0), k * 0.6), 1.0);
        }
        // Aurora light on the snow.
        for y in ground as i32..h as i32 {
            let k = 1.0 - (y as f32 - ground) / (h - ground).max(1.0);
            for x in 0..c.w() as i32 {
                c.add(x, y, green, 0.035 * glow * k);
            }
        }
        // Hamlet: smoke behind, cabins with warm windows.
        let warm = PAL.get(6);
        for p in self.puffs.iter() {
            let k = p.age / p.life;
            c.glow(
                p.x,
                p.y,
                p.r * (1.0 + 3.5 * k) * 1.8,
                PAL.get(1).lerp(PAL.get(4), 0.25),
                0.11 * ease::bump(k * 0.8 + 0.1),
            );
        }
        let wall = Rgb::hex(0x0b0d12);
        for (ci, cab) in self.cabins.iter().enumerate() {
            let gy = ground + 3.0 * u;
            let (x0, x1) = (cab.x - cab.w * 0.5, cab.x + cab.w * 0.5);
            let top = gy - cab.h;
            c.fill_rect(x0, top, x1, gy, wall, 1.0);
            if let Some(cx) = cab.chimney {
                let chx = x0 + cx * cab.w;
                let ctop = top - cab.roof * (1.0 - (cx - 0.5).abs() * 2.0) - 1.5 * u;
                c.fill_rect(chx - 0.9 * u, ctop, chx + 0.9 * u, top, wall, 1.0);
            }
            // Snow-laden gable, faintly lit by the aurora.
            let peak = top - cab.roof;
            let mut y = peak.floor();
            while y < top {
                let k = ((y + 0.5 - peak) / cab.roof).clamp(0.0, 1.0);
                let half = (cab.w * 0.5 + cab.w * 0.12) * k;
                let snow =
                    PAL.get(1).mix_ok(PAL.get(4), 0.35 + 0.25 * (1.0 - k)) + green * (0.03 * glow);
                c.hspan(y as i32, cab.x - half, cab.x + half, snow, 1.0);
                y += 1.0;
            }
            for (wi, &(dx, dy, on_at)) in cab.windows.iter().enumerate() {
                // Lit during the arc; now and then a window goes dark for a while.
                let block = (t / 45.0).floor() as u64;
                let off = hash_f32(ci as u64 * 31 + wi as u64, block) < 0.12 && t > 20.0;
                let lv = ease::smoothstep(on_at, on_at + 1.2, t) * if off { 0.0 } else { 1.0 };
                let (wx, wy) = (x0 + dx * cab.w, top + dy * cab.h);
                let flick = 0.92 + 0.08 * self.noise.simplex2(wx * 0.3, t * 0.6);
                c.fill_rect(
                    wx - 0.9 * u,
                    wy - 0.9 * u,
                    wx + 0.9 * u,
                    wy + 0.9 * u,
                    (PAL.get(0) * 0.5).lerp(warm, lv * flick),
                    1.0,
                );
                if lv > 0.0 {
                    c.glow(wx, wy, 3.5 * u, warm, 0.09 * lv);
                    c.glow(wx, gy + 1.5 * u, 3.0 * u, warm, 0.025 * lv);
                }
            }
        }
        draw_trees(c, &self.near, ground + 3.0 * u, PAL.get(5), 1.0, 0.18, u);

        // Sleigh crossing the moon: a dark silhouette, only visible against light.
        if let Some(s) = &self.sleigh {
            let k = s.age / s.dur;
            let span = mr * 9.0;
            let x = mx + s.dir * (k - 0.5) * span;
            let y = my + mr * 0.2 - (k * std::f32::consts::PI).sin() * mr * 0.5;
            draw_sleigh(c, x, y, s.dir, u * 0.9);
        }

        // Snow, back to front by depth.
        let snow = PAL.get(4);
        for f in &self.flakes {
            let d = f.depth;
            let b = (0.07 + 0.7 * d * d) * intro;
            if d > 0.75 {
                c.disc(f.x, f.y, 0.55 * u * (0.6 + d), snow, b * 0.8);
            } else {
                c.splat(f.x, f.y, snow, b, true);
            }
        }

        c.bloom(0.4, (1.5 * u).max(1.0) as usize, 0.3);
        if intro < 1.0 {
            c.scale(ease::in_out_sine(intro).max(0.0));
        }
    }
}

fn draw_trees(c: &mut Canvas, trees: &[Tree], base: f32, col: Rgb, a: f32, snowy: f32, u: f32) {
    let snow = PAL.get(4);
    for t in trees {
        let top = base - t.h;
        let y0 = top.floor() as i32;
        for y in y0..base.ceil() as i32 {
            let r = ((y as f32 + 0.5 - top) / t.h).clamp(0.0, 1.0);
            // Tiered silhouette: sawtooth over height, widening downward.
            let tier = (r * t.tiers).fract();
            let half = t.w * 0.5 * r.powf(0.85) * (0.55 + 0.45 * tier) + 0.3 * u;
            let cx = t.x + t.lean * (1.0 - r) * t.h;
            c.hspan(y, cx - half, cx + half, col, a);
            // Snow catches on tier edges.
            if snowy > 0.0 && tier > 0.86 && r > 0.1 && r < 0.6 {
                let k = snowy * (tier - 0.86) * 5.0 * (1.0 - r);
                c.hspan(y, cx - half, cx - half * 0.6, snow, k);
                c.hspan(y, cx + half * 0.7, cx + half, snow, k * 0.5);
            }
        }
        // Trunk.
        c.fill_rect(
            t.x - 0.4 * u,
            base - 0.5,
            t.x + 0.4 * u,
            base + 2.0 * u,
            col,
            a,
        );
    }
}

fn draw_sleigh(c: &mut Canvas, x: f32, y: f32, dir: f32, s: f32) {
    let ink = Rgb::hex(0x03050a);
    // Four reindeer ahead, a sleigh behind, joined by a thin line.
    for i in 0..4 {
        let rx = x + dir * (i as f32 * 3.2 + 4.0) * s;
        let bob = ((i as f32) * 1.3).sin() * 0.4 * s;
        c.fill_rect(
            rx - 1.0 * s,
            y - 0.6 * s + bob,
            rx + 1.0 * s,
            y + 0.4 * s + bob,
            ink,
            0.95,
        );
        c.fill_rect(
            rx + dir * 0.9 * s - 0.3 * s,
            y - 1.4 * s + bob,
            rx + dir * 0.9 * s + 0.3 * s,
            y - 0.4 * s + bob,
            ink,
            0.95,
        );
        c.stroke(
            rx - 0.7 * s,
            y + 0.4 * s + bob,
            rx - 0.9 * s,
            y + 1.3 * s + bob,
            0.4 * s,
            ink,
            0.9,
        );
        c.stroke(
            rx + 0.7 * s,
            y + 0.4 * s + bob,
            rx + 0.9 * s,
            y + 1.3 * s + bob,
            0.4 * s,
            ink,
            0.9,
        );
    }
    c.stroke(
        x + dir * 1.5 * s,
        y,
        x + dir * 13.0 * s,
        y - 0.2 * s,
        0.25 * s,
        ink,
        0.8,
    );
    c.fill_rect(
        x - 1.8 * s,
        y - 0.8 * s,
        x + 1.8 * s,
        y + 0.8 * s,
        ink,
        0.95,
    );
    c.stroke(
        x - 2.2 * s,
        y + 1.2 * s,
        x + 2.2 * s,
        y + 1.2 * s,
        0.4 * s,
        ink,
        0.95,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_half_the_seeds_have_a_hamlet() {
        let n = (0..200u64)
            .filter(|&s| Aurora::new(s, Size::new(90, 160)).hamlet)
            .count();
        assert!((60..140).contains(&n), "{n}/200 hamlets");
    }
}
