//! Fireplace v1: a stone hearth in a dark room. Flames are scrolling, domain-warped
//! noise shaped by a per-column height profile and mapped through a heat ramp; logs
//! glow along noise cracks; sparks rise with buoyancy; the surround and mantle are
//! lit by a smoothed flicker term. Arc: embers → flames catch → first pop → the room
//! warms. Idle: slow drifts in intensity, pops every 10–40 s, a log settles every few
//! minutes.

use engine::prelude::*;

const PAL: Palette = Palette(&[
    0x060405, // 0 room dark
    0x2a1a14, // 1 stone / wood brown
    0x7d2814, // 2 ember red
    0xd0601e, // 3 flame orange
    0xefa441, // 4 amber
    0xf6dba0, // 5 pale flame core
    0x16233a, // 6 night blue (window)
]);

struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max: f32,
}

struct Log {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    r: f32,
    seed: f32,
}

struct Layout {
    /// Opening: left, right, top, bottom (px).
    ox0: f32,
    ox1: f32,
    oy0: f32,
    oy1: f32,
    mantle_y: f32,
    mantle_h: f32,
    sx0: f32,
    sx1: f32,
    floor_y: f32,
    fire_cx: f32,
    base_y: f32,
}

pub struct Fireplace {
    size: Size,
    rng: Rng,
    noise: Noise,
    t: f32,
    lay: Layout,
    logs: Vec<Log>,
    sparks: Pool<Spark>,
    /// Smoothed light level of the fire (drives room lighting).
    light: f32,
    flare: f32,
    next_pop: f32,
    next_settle: f32,
    lean: f32,
    stone_seed: f32,
    seed: u64,
    win_w: f32,
    warmth: f32,
    /// Mantle objects: (kind 0 candle | 1 sprig jar | 2 vase, x fraction of shelf, scale).
    objects: Vec<(u8, f32, f32)>,
}

fn layout(size: Size) -> Layout {
    let (w, h) = (size.w as f32, size.h as f32);
    let cx = w * 0.5;
    let ow = (w * 0.64).min(h * 0.62);
    let oh = h * 0.27;
    let floor_y = h * 0.84;
    let oy1 = floor_y - h * 0.015;
    let oy0 = oy1 - oh;
    let sw = (ow * 1.42).min(w * 0.97);
    Layout {
        ox0: cx - ow / 2.0,
        ox1: cx + ow / 2.0,
        oy0,
        oy1,
        mantle_y: oy0 - h * 0.075,
        mantle_h: h * 0.022,
        sx0: cx - sw / 2.0,
        sx1: cx + sw / 2.0,
        floor_y,
        fire_cx: cx,
        base_y: oy1 - oh * 0.16,
    }
}

impl Fireplace {
    fn u(&self) -> f32 {
        self.size.h as f32 / 160.0
    }

    fn make_logs(&mut self) {
        let l = &self.lay;
        let ow = l.ox1 - l.ox0;
        let rng = &mut self.rng;
        let b = l.base_y;
        let r = ow * 0.055;
        self.logs = vec![
            Log {
                x0: l.fire_cx - ow * rng.range(0.36, 0.42),
                y0: b + r * 0.6,
                x1: l.fire_cx + ow * rng.range(0.15, 0.25),
                y1: b - r * rng.range(0.2, 0.8),
                r,
                seed: rng.range(0.0, 99.0),
            },
            Log {
                x0: l.fire_cx + ow * rng.range(0.36, 0.42),
                y0: b + r * 0.5,
                x1: l.fire_cx - ow * rng.range(0.1, 0.2),
                y1: b - r * rng.range(0.6, 1.4),
                r: r * 0.9,
                seed: rng.range(0.0, 99.0),
            },
            Log {
                x0: l.fire_cx - ow * 0.3,
                y0: b + r * 1.6,
                x1: l.fire_cx + ow * 0.3,
                y1: b + r * 1.5,
                r: r * 1.05,
                seed: rng.range(0.0, 99.0),
            },
        ];
    }

    /// Fire intensity: kindles over the first seconds, then drifts slowly.
    fn intensity(&self) -> f32 {
        let t = self.t;
        let kindle = 0.12 + 0.88 * ease::smoothstep(1.0, 7.5, t);
        let drift = 0.82 + 0.18 * self.noise.fbm2(t * 0.013, 4.2, 2);
        kindle * lerp(1.0, drift, ease::smoothstep(10.0, 30.0, t)) + 0.35 * self.flare
    }

    fn burst(&mut self, n: usize, power: f32) {
        let u = self.u();
        let l = &self.lay;
        let ow = l.ox1 - l.ox0;
        for _ in 0..n {
            let x = l.fire_cx + self.rng.signed() * ow * 0.25;
            self.sparks.spawn(Spark {
                x,
                y: l.base_y - self.rng.range(0.0, 4.0) * u,
                vx: self.rng.signed() * 14.0 * u * power,
                vy: -self.rng.range(18.0, 40.0) * u * power,
                life: 0.0,
                max: self.rng.range(1.0, 2.6),
            });
        }
    }
}

impl Piece for Fireplace {
    fn meta() -> Meta {
        Meta {
            name: "fireplace",
            title: "Fireplace",
            tagline: "A hearth to leave burning for hours",
            mode: Mode::Half,
            palette: PAL,
            triggers: &["pop", "settle"],
            clip_offset: 0.0,
            clip_events: &[(6.5, "pop")],
        }
    }

    fn new(seed: u64, size: Size) -> Self {
        let mut rng = Rng::new(seed);
        let lean = rng.signed() * 0.15;
        let stone_seed = rng.range(0.0, 500.0);
        let mut f = Fireplace {
            size,
            noise: Noise::new(seed),
            t: 0.0,
            lay: layout(size),
            logs: Vec::new(),
            sparks: Pool::new(400),
            light: 0.1,
            flare: 0.0,
            next_pop: rng.range(12.0, 30.0),
            next_settle: rng.exp(180.0) + 60.0,
            lean,
            stone_seed,
            seed,
            win_w: rng.range(0.13, 0.2),
            warmth: rng.range(-0.06, 0.08),
            objects: {
                let n = rng.range_i(1, 4) as usize;
                let mut xs: Vec<f32> = Vec::new();
                let mut v = Vec::new();
                while v.len() < n {
                    let x = rng.range(0.08, 0.92);
                    if xs.iter().all(|&o| (o - x).abs() > 0.16) && !(0.35..0.65).contains(&x) {
                        xs.push(x);
                        v.push((rng.range_i(0, 3) as u8, x, rng.range(0.8, 1.2)));
                    }
                }
                v
            },
            rng,
        };
        f.make_logs();
        f
    }

    fn resize(&mut self, size: Size) {
        self.size = size;
        self.lay = layout(size);
        self.make_logs();
        self.sparks.clear();
    }

    fn update(&mut self, tk: &Tick) {
        let dt = tk.dt;
        self.t += dt;
        let t = self.t;
        let u = self.u();
        let inten = self.intensity();
        // Light flickers fast but is smoothed so it never strobes.
        let raw = inten * (0.82 + 0.18 * self.noise.simplex2(t * 1.7, 0.5));
        self.light = approach(self.light, raw, 3.0, dt);
        self.flare = approach(self.flare, 0.0, 0.6, dt);

        if t >= self.next_pop {
            self.on_event(&Event::Trigger("pop".into()));
        }
        if t >= self.next_settle {
            self.on_event(&Event::Trigger("settle".into()));
        }
        // Steady trickle of embers.
        if self.rng.chance(dt * 2.5 * inten) {
            self.burst(1, 0.7);
        }
        let noise = &self.noise;
        let top = self.lay.mantle_y;
        self.sparks.update(|s| {
            s.life += dt;
            s.vy -= 6.0 * u * dt; // buoyancy
            s.vx += noise.simplex2(s.x * 0.2, t * 0.8 + s.max) * 30.0 * u * dt;
            s.vx *= 1.0 - 0.8 * dt;
            s.vy *= 1.0 - 0.5 * dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            s.life < s.max && s.y > top
        });
    }

    fn on_event(&mut self, e: &Event) {
        match e {
            Event::Trigger(n) if n == "pop" => {
                let n = self.rng.range_i(5, 12) as usize;
                self.burst(n, 1.0);
                self.flare = self.flare.max(0.25);
                self.next_pop = self.t + self.rng.range(10.0, 40.0);
            }
            Event::Trigger(n) if n == "settle" => {
                self.burst(30, 1.3);
                self.flare = 0.8;
                let ow = self.lay.ox1 - self.lay.ox0;
                if let Some(l) = self.logs.get_mut(1) {
                    l.y1 += ow * 0.03;
                    l.y0 += ow * 0.01;
                }
                self.next_settle = self.t + self.rng.exp(200.0) + 90.0;
            }
            Event::Shake | Event::Key(_) => {
                self.burst(8, 1.0);
                self.flare = self.flare.max(0.2);
            }
            _ => {}
        }
    }

    fn draw(&self, c: &mut Canvas) {
        let (w, h) = (c.fw(), c.fh());
        let u = self.u();
        let t = self.t;
        let l = &self.lay;
        let light = self.light;
        let inten = self.intensity();
        let stone =
            PAL.get(1).lerp(PAL.get(3), self.warmth.max(0.0)) * (1.0 + self.warmth.min(0.0));
        let amber = PAL.get(4);
        let dark = PAL.get(0);
        let (fx, fy) = (l.fire_cx, l.base_y - (l.oy1 - l.oy0) * 0.25);
        let lit = |x: f32, y: f32| -> f32 {
            let d2 = ((x - fx) / w).powi(2) + ((y - fy) / h).powi(2) * 1.3;
            0.025 + light * 0.9 / (1.0 + d2 * 45.0)
        };

        // Room: wall, floor, all lit by the fire.
        for y in 0..c.h() {
            let yf = y as f32 + 0.5;
            let base = if yf > l.floor_y {
                stone.lerp(dark, 0.35)
            } else {
                dark.lerp(stone, 0.35)
            };
            for x in 0..c.w() {
                let xf = x as f32 + 0.5;
                let k = lit(xf, yf);
                let plaster = 0.9 + 0.1 * self.noise.fbm2(xf * 0.05 / u, yf * 0.05 / u, 2);
                let (vx, vy) = (xf / w - 0.5, yf / h - 0.55);
                let vig = (1.0 - (vx * vx * 1.6 + vy * vy) * 1.4).clamp(0.35, 1.0);
                let col = base.lerp(amber * 0.6, 0.12) * (k * 2.2 * plaster * vig);
                c.over(x as i32, y as i32, col, 1.0);
            }
        }
        // A small window above the mantle: the cold night outside, slow snow.
        let (wx0, wx1) = (
            fx - (l.sx1 - l.sx0) * self.win_w,
            fx + (l.sx1 - l.sx0) * self.win_w,
        );
        let (wy1, wy0) = (
            l.mantle_y - h * 0.06,
            l.mantle_y - h * 0.06 - (wx1 - wx0) * 1.25,
        );
        if wy0 > h * 0.04 {
            let night = PAL.get(6);
            for y in wy0 as i32..wy1 as i32 {
                let k = (y as f32 - wy0) / (wy1 - wy0);
                c.fill_rect(
                    wx0,
                    y as f32,
                    wx1,
                    y as f32 + 1.0,
                    (night * 0.75).lerp(night * 0.35, 1.0 - k),
                    1.0,
                );
            }
            // Snow outside, slow and sparse.
            for i in 0..((wx1 - wx0) * (wy1 - wy0) / (30.0 * u * u)) as u64 {
                let sd = self.seed;
                let sx = hash_f32(i, sd ^ 1);
                let sp = 0.03 + 0.05 * hash_f32(i, sd ^ 2);
                let sy = (hash_f32(i, sd ^ 3) + t * sp).fract();
                let wob = (t * 0.7 + i as f32).sin() * 0.6 * u;
                c.splat(
                    wx0 + sx * (wx1 - wx0) + wob,
                    wy0 + sy * (wy1 - wy0),
                    PAL.get(5).lerp(Rgb::WHITE, 0.6),
                    0.12 + 0.22 * hash_f32(i, sd ^ 4),
                    true,
                );
            }
            // Snow on the sill, frame and mullions, lit warm from the room.
            let frame = Rgb::hex(0x3a2418) * (lit(fx, wy1) * 2.4);
            let fw_ = 1.2 * u;
            c.fill_rect(wx0 - fw_, wy0 - fw_, wx1 + fw_, wy0, frame, 1.0);
            c.fill_rect(wx0 - fw_, wy1, wx1 + fw_, wy1 + fw_ * 1.5, frame, 1.0);
            c.fill_rect(wx0 - fw_, wy0, wx0, wy1, frame, 1.0);
            c.fill_rect(wx1, wy0, wx1 + fw_, wy1, frame, 1.0);
            let mx = (wx0 + wx1) * 0.5;
            c.fill_rect(mx - fw_ * 0.4, wy0, mx + fw_ * 0.4, wy1, frame, 1.0);
            let my = (wy0 + wy1) * 0.5;
            c.fill_rect(wx0, my - fw_ * 0.4, wx1, my + fw_ * 0.4, frame, 1.0);
            c.fill_rect(wx0, wy1 - 1.2 * u, wx1, wy1, Rgb::hex(0xc8d2dc) * 0.5, 0.8);
        }
        // Stone surround: irregular blocks, lit.
        let (bw, bh) = (7.0 * u, 4.0 * u);
        for y in l.mantle_y.max(0.0) as i32..l.floor_y as i32 {
            let yf = y as f32 + 0.5;
            let row = (yf / bh).floor();
            for x in l.sx0.max(0.0) as i32..l.sx1.min(w) as i32 {
                let xf = x as f32 + 0.5;
                let off = if row as i32 % 2 == 0 { 0.0 } else { bw * 0.5 };
                let col_i = ((xf + off) / bw).floor();
                let jitter = hash_f32(row as u64 * 977 + col_i as u64, self.stone_seed as u64);
                let mortar = ((xf + off) % bw < 0.8 * u) || (yf % bh < 0.8 * u);
                let shade = if mortar { 0.45 } else { 0.8 + 0.4 * jitter };
                let k = lit(xf, yf);
                c.over(x, y, stone * (shade * k * 2.6), 1.0);
            }
        }
        // Mantle shelf: a beam catching light on its lower edge.
        let wood = Rgb::hex(0x3a2418);
        for y in l.mantle_y as i32..(l.mantle_y + l.mantle_h) as i32 {
            let yf = y as f32 + 0.5;
            let under = (yf - l.mantle_y) / l.mantle_h;
            for x in (l.sx0 - 2.0 * u).max(0.0) as i32..(l.sx1 + 2.0 * u).min(w) as i32 {
                let k = lit(x as f32, yf) * (0.8 + 0.6 * under);
                let grain = 0.9 + 0.1 * self.noise.simplex2(x as f32 * 0.08 / u, yf * 0.9 / u);
                c.over(x, y, wood * (k * 2.4 * grain), 1.0);
            }
        }
        // Mantle objects: dark silhouettes, warm rim light from below.
        let ink = Rgb::hex(0x0d0807);
        let rim = amber * (0.5 * light);
        for &(kind, xf_, sc) in &self.objects {
            let ox = l.sx0 + (l.sx1 - l.sx0) * xf_;
            let oy = l.mantle_y;
            let s_ = u * sc;
            match kind {
                0 => {
                    // Candle on a little dish, with a calm flame.
                    c.fill_rect(ox - 2.2 * s_, oy - 0.8 * s_, ox + 2.2 * s_, oy, ink, 1.0);
                    let ch = 7.0 * s_;
                    c.fill_rect(
                        ox - 1.0 * s_,
                        oy - ch,
                        ox + 1.0 * s_,
                        oy - 0.8 * s_,
                        Rgb::hex(0xd8cbb0) * (0.25 + 0.6 * light),
                        1.0,
                    );
                    let fl = 0.85 + 0.15 * self.noise.simplex2(t * 2.3, xf_ * 9.0);
                    c.glow(ox, oy - ch - 1.5 * s_, 5.0 * s_, amber, 0.12 * fl);
                    c.disc(ox, oy - ch - 1.3 * s_, 0.7 * s_ * fl, PAL.get(5), 0.9);
                }
                1 => {
                    // Jar with a pine sprig.
                    c.fill_rect(ox - 1.8 * s_, oy - 4.5 * s_, ox + 1.8 * s_, oy, ink, 1.0);
                    for k in 0..5 {
                        let a = -0.9 + k as f32 * 0.45;
                        let len = (6.0 + 2.0 * hash_f32(k, self.seed)) * s_;
                        let (ex, ey) = (ox + a.sin() * len, oy - 4.5 * s_ - a.cos().abs() * len);
                        c.stroke(ox, oy - 4.5 * s_, ex, ey, 0.6 * s_, Rgb::hex(0x0f1a12), 1.0);
                    }
                    c.stroke(
                        ox - 1.8 * s_,
                        oy - 0.3 * s_,
                        ox + 1.8 * s_,
                        oy - 0.3 * s_,
                        0.4 * s_,
                        rim,
                        1.0,
                    );
                }
                _ => {
                    // Small round vase.
                    c.disc(ox, oy - 2.6 * s_, 2.6 * s_, ink, 1.0);
                    c.fill_rect(
                        ox - 0.9 * s_,
                        oy - 6.5 * s_,
                        ox + 0.9 * s_,
                        oy - 3.5 * s_,
                        ink,
                        1.0,
                    );
                    c.stroke(
                        ox - 2.0 * s_,
                        oy - 0.6 * s_,
                        ox + 2.0 * s_,
                        oy - 0.6 * s_,
                        0.5 * s_,
                        rim,
                        1.0,
                    );
                }
            }
        }
        // Opening: deep soot-black firebox with a back wall faintly lit.
        let back = Rgb::hex(0x120807);
        for y in l.oy0 as i32..l.oy1 as i32 {
            let yf = y as f32 + 0.5;
            let arch = ((yf - l.oy0) / (l.oy1 - l.oy0)).clamp(0.0, 1.0);
            for x in l.ox0 as i32..l.ox1 as i32 {
                let xf = x as f32 + 0.5;
                let k = 0.4
                    + light
                        * 1.2
                        * arch
                        * (1.0 - ((xf - fx) / (l.ox1 - l.ox0)).abs() * 1.4).max(0.0);
                c.over(x, y, back * k * 1.5, 1.0);
            }
        }

        let ow = l.ox1 - l.ox0;
        let ember = PAL.get(2);
        let orange = PAL.get(3);
        // Flames: additive, scrolling warped noise inside a height envelope.
        let core = PAL.get(5);
        let fh = (l.oy1 - l.oy0) * 0.95;
        let fw = ow * 0.42;
        for y in l.oy0 as i32..(l.base_y + 3.0 * u) as i32 {
            let yf = y as f32 + 0.5;
            let rise = (l.base_y - yf) / fh; // 0 at base, 1 at top
            for x in (fx - fw * 1.2) as i32..(fx + fw * 1.2) as i32 {
                let xf = x as f32 + 0.5;
                let lx = (xf - fx) / fw - self.lean * rise; // −1..1 across the fire
                if lx.abs() > 1.2 {
                    continue;
                }
                let (nx, ny) = (xf / (fh * 0.16), yf / (fh * 0.5));
                let wx = self.noise.simplex3(nx * 0.7, ny * 0.5 + t * 0.9, t * 0.2) * 0.45;
                let profile = (1.0 - (lx + wx * 0.4).abs().powf(1.6)).max(0.0);
                let height = inten
                    * profile
                    * (0.55 + 0.45 * self.noise.fbm2((lx + 5.0) * 1.3, t * 0.7, 2).abs() * 2.0);
                let turb = self.noise.fbm3(nx + wx, ny + t * 2.2, t * 0.5, 3);
                let heat = ((1.0 - rise / height.max(0.02)) * 1.1 + turb * 0.75 - 0.1)
                    .clamp(0.0, 1.0)
                    * ease::smoothstep(-0.02, 0.12, rise);
                if heat < 0.08 {
                    continue;
                }
                let col = if heat < 0.4 {
                    ember.lerp(orange, (heat - 0.08) / 0.32)
                } else if heat < 0.75 {
                    orange.lerp(amber, (heat - 0.4) / 0.35)
                } else {
                    amber.lerp(core, (heat - 0.75) / 0.25)
                };
                c.add(x, y, col, heat.powf(1.3) * 0.85);
            }
        }

        // Logs: dark bark with breathing ember cracks underneath.
        let bark = Rgb::hex(0x1a0f0a);
        for lg in &self.logs {
            c.stroke(lg.x0, lg.y0, lg.x1, lg.y1, lg.r * 2.0, bark, 1.0);
            // Rim light along the upper edge, from the flames behind.
            c.stroke(
                lg.x0,
                lg.y0 - lg.r * 0.75,
                lg.x1,
                lg.y1 - lg.r * 0.75,
                lg.r * 0.45,
                amber.lerp(ember, 0.4),
                0.35 * light,
            );
            let n = (lg.r * 6.0).max(8.0) as usize;
            let len = ((lg.x1 - lg.x0).powi(2) + (lg.y1 - lg.y0).powi(2)).sqrt();
            let steps = (len / (0.7 * u)) as usize;
            for i in 0..steps {
                let k = i as f32 / steps.max(1) as f32;
                let x = lerp(lg.x0, lg.x1, k);
                let y = lerp(lg.y0, lg.y1, k) + lg.r * 0.55;
                let crack = self.noise.simplex2(k * len * 0.35 / u + lg.seed, t * 0.18);
                let g = ease::smoothstep(0.15, 0.6, crack) * (0.6 + 0.5 * inten);
                if g > 0.0 {
                    c.add(x as i32, y as i32, ember.lerp(orange, g), g * 0.8);
                }
            }
            let _ = n;
        }

        // Coal bed.
        for y in (l.base_y + 2.0 * u) as i32..l.oy1 as i32 {
            for x in (fx - ow * 0.4) as i32..(fx + ow * 0.4) as i32 {
                let (xf, yf) = (x as f32, y as f32);
                let n = self.noise.fbm3(xf * 0.25 / u, yf * 0.25 / u, t * 0.25, 2);
                let edge = 1.0 - ((xf - fx) / (ow * 0.4)).abs().powi(2);
                let g = ((n * 0.5 + 0.5) * edge * (0.5 + 0.6 * inten)).clamp(0.0, 1.0);
                c.add(x, y, ember.lerp(orange, g * g), g * 0.9);
            }
        }

        // Sparks.
        for s in self.sparks.iter() {
            let k = 1.0 - s.life / s.max;
            let col = orange.lerp(amber, k);
            c.splat(s.x, s.y, col, k * 0.9, true);
        }

        // Warm haze on the floor in front of the hearth.
        c.glow(fx, l.floor_y + 2.0 * u, ow * 0.9, amber, 0.05 * light);
        c.bloom(0.45, (2.0 * u).max(1.0) as usize, 0.4);
        let fade = ease::smoothstep(0.0, 1.5, t);
        if fade < 1.0 {
            c.scale(fade);
        }
    }
}
