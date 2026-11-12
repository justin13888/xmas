//! Village v1: cabins on three layers of snowy hills. Dusk deepens into night while
//! windows light one by one; chimney smoke bends with the wind; snow falls gently.
//! Idle: windows occasionally go dark or come on, wind gusts bend the smoke, and now
//! and then someone walks between houses with a lantern.

use engine::prelude::*;

const PAL: Palette = Palette(&[
    0x070b16, // 0 night
    0x4a3d63, // 1 twilight violet
    0x34445f, // 2 snow in shadow
    0xc5d0de, // 3 moonlit snow
    0x120e12, // 4 cabin dark
    0xefb15c, // 5 window warm
    0x5d667a, // 6 smoke
]);

struct Window {
    dx: f32,
    dy: f32,
    on_at: f32,
    lit: bool,
    level: f32,
}

struct Cabin {
    layer: usize,
    x: f32,
    w: f32,
    h: f32,
    roof: f32,
    chimney: Option<f32>,
    windows: Vec<Window>,
    smoke_acc: f32,
}

struct Pine {
    layer: usize,
    x: f32,
    h: f32,
}

struct Puff {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    r: f32,
    layer: usize,
}

struct Flake {
    x: f32,
    y: f32,
    d: f32,
    ph: f32,
}

struct Lantern {
    layer: usize,
    x: f32,
    dir: f32,
    age: f32,
    life: f32,
}

pub struct Village {
    size: Size,
    rng: Rng,
    noise: Noise,
    t: f32,
    hill_seed: [f32; 3],
    cabins: Vec<Cabin>,
    pines: Vec<Pine>,
    puffs: Pool<Puff>,
    flakes: Vec<Flake>,
    wind: f32,
    gust_t: f32,
    next_gust: f32,
    lantern: Option<Lantern>,
    next_lantern: f32,
    next_toggle: f32,
}

/// Layer depth parameters: (base y fraction, hill amplitude fraction, scale).
const LAYERS: [(f32, f32, f32); 3] = [(0.55, 0.08, 0.55), (0.68, 0.10, 0.8), (0.84, 0.09, 1.15)];

impl Village {
    fn u(&self) -> f32 {
        self.size.h as f32 / 160.0
    }

    fn hill_y(&self, layer: usize, x: f32) -> f32 {
        let (h, w) = (self.size.h as f32, self.size.w as f32);
        let (base, amp, _) = LAYERS[layer];
        let n = self
            .noise
            .fbm2(x / h * 0.9 + self.hill_seed[layer], layer as f32 * 7.3, 2);
        let _ = w;
        (base + amp * n) * h
    }

    fn build(&mut self) {
        let (w, _h) = (self.size.w as f32, self.size.h as f32);
        let u = self.u();
        let mut rng = Rng::new(self.rng.clone().next_u64() ^ 0xCAB1);
        let mut cabins = Vec::new();
        for layer in 0..3 {
            let sc = LAYERS[layer].2 * u;
            let mut x = rng.range(0.0, 20.0) * sc;
            while x < w {
                if rng.chance(0.62) {
                    let cw = rng.range(9.0, 19.0) * sc;
                    let tall = rng.chance(0.25);
                    let ch = cw
                        * if tall {
                            rng.range(0.85, 1.05)
                        } else {
                            rng.range(0.5, 0.72)
                        };
                    let nwin = rng.range_i(1, 4);
                    let windows = (0..nwin)
                        .map(|i| Window {
                            dx: (i as f32 + 0.5) / nwin as f32 + rng.signed() * 0.05,
                            dy: if tall && i % 2 == 1 {
                                rng.range(0.2, 0.3)
                            } else {
                                rng.range(0.4, 0.62)
                            },
                            on_at: rng.range(0.8, 9.0) + layer as f32 * 0.3,
                            lit: rng.chance(0.85),
                            level: 0.0,
                        })
                        .collect();
                    cabins.push(Cabin {
                        layer,
                        x: x + cw * 0.5,
                        w: cw,
                        h: ch,
                        roof: cw * rng.range(0.32, 0.45),
                        chimney: rng.chance(0.75).then(|| rng.range(0.15, 0.8)),
                        windows,
                        smoke_acc: rng.f32(),
                    });
                    x += cw + rng.range(3.0, 30.0) * sc;
                } else {
                    x += rng.range(8.0, 25.0) * sc;
                }
            }
        }
        // Pines in the gaps.
        let mut pines = Vec::new();
        for layer in 0..3 {
            let sc = LAYERS[layer].2 * u;
            let mut x = 0.0;
            while x < w {
                x += rng.range(2.5, 9.0) * sc;
                let clear = cabins
                    .iter()
                    .filter(|c: &&Cabin| c.layer == layer)
                    .all(|c| (c.x - x).abs() > c.w * 0.6 + 2.0 * sc);
                if clear && rng.chance(0.55) {
                    pines.push(Pine {
                        layer,
                        x,
                        h: rng.range(7.0, 16.0) * sc,
                    });
                }
            }
        }
        self.pines = pines;
        self.cabins = cabins;
    }
}

impl Piece for Village {
    fn meta() -> Meta {
        Meta {
            name: "village",
            title: "Night village",
            tagline: "Windows light up one by one across the snowy hills",
            mode: Mode::Half,
            palette: PAL,
            triggers: &["lantern", "gust"],
            clip_offset: 0.0,
            clip_events: &[(5.0, "lantern")],
        }
    }

    fn new(seed: u64, size: Size) -> Self {
        let mut rng = Rng::new(seed);
        let (w, h) = (size.w as f32, size.h as f32);
        let n = ((w * h) / 220.0).clamp(15.0, 1200.0) as usize;
        let flakes = (0..n)
            .map(|_| Flake {
                x: rng.f32() * w,
                y: rng.f32() * h,
                d: rng.f32().powf(1.8),
                ph: rng.range(0.0, 6.0),
            })
            .collect();
        let mut v = Village {
            size,
            noise: Noise::new(seed),
            t: 0.0,
            hill_seed: [
                rng.range(0.0, 50.0),
                rng.range(0.0, 50.0),
                rng.range(0.0, 50.0),
            ],
            cabins: Vec::new(),
            pines: Vec::new(),
            puffs: Pool::new(900),
            flakes,
            wind: 0.0,
            gust_t: -100.0,
            next_gust: rng.range(20.0, 50.0),
            lantern: None,
            next_lantern: rng.exp(120.0) + 40.0,
            next_toggle: rng.range(12.0, 25.0),
            rng,
        };
        v.build();
        v
    }

    fn resize(&mut self, size: Size) {
        let old = self.size;
        self.size = size;
        for f in &mut self.flakes {
            f.x *= size.w as f32 / old.w.max(1) as f32;
            f.y *= size.h as f32 / old.h.max(1) as f32;
        }
        let t = self.t;
        self.build();
        // Rebuilt cabins come in already lit if the night has begun.
        for c in &mut self.cabins {
            for win in &mut c.windows {
                if t > win.on_at {
                    win.level = if win.lit { 1.0 } else { 0.0 };
                }
            }
        }
        self.puffs.clear();
    }

    fn update(&mut self, tk: &Tick) {
        let dt = tk.dt;
        self.t += dt;
        let t = self.t;
        let u = self.u();
        let (w, h) = (self.size.w as f32, self.size.h as f32);

        if t >= self.next_gust {
            self.gust_t = t;
            self.next_gust = t + self.rng.range(30.0, 80.0);
        }
        let g = ease::Envelope {
            attack: 3.0,
            hold: 3.0,
            release: 5.0,
        }
        .at(t - self.gust_t);
        self.wind = (1.5 + 2.5 * self.noise.fbm2(t * 0.04, 2.2, 2)) * u + g * 9.0 * u;

        // Windows: fade toward their target; occasionally someone flips a light.
        if t >= self.next_toggle && !self.cabins.is_empty() {
            let ci = self.rng.range_i(0, self.cabins.len() as i64) as usize;
            if let Some(win) = self.cabins[ci].windows.first_mut() {
                win.lit = !win.lit || self.rng.chance(0.3);
            }
            self.next_toggle = t + self.rng.range(8.0, 25.0);
        }
        for c in &mut self.cabins {
            for win in &mut c.windows {
                let target = if t >= win.on_at && win.lit { 1.0 } else { 0.0 };
                win.level = approach(win.level, target, 1.6, dt);
            }
        }

        // Chimney smoke.
        let mut spawns = Vec::new();
        for c in &mut self.cabins {
            if let Some(cx) = c.chimney {
                c.smoke_acc += dt * 2.2 * ease::smoothstep(0.5, 4.0, t);
                while c.smoke_acc >= 1.0 {
                    c.smoke_acc -= 1.0;
                    spawns.push((c.layer, c.x - c.w * 0.5 + cx * c.w, c.roof, c.h));
                }
            }
        }
        for (layer, x, _roof, _ch) in spawns {
            let sc = LAYERS[layer].2 * u;
            let y = self.chimney_top(layer, x);
            self.puffs.spawn(Puff {
                x,
                y,
                vx: self.rng.signed() * 0.5 * sc,
                vy: -self.rng.range(4.0, 6.0) * sc,
                age: 0.0,
                life: self.rng.range(4.0, 7.0),
                r: self.rng.range(0.7, 1.1) * sc,
                layer,
            });
        }
        let wind = self.wind;
        let noise = &self.noise;
        self.puffs.update(|p| {
            let sc = LAYERS[p.layer].2;
            p.age += dt;
            p.vx += (wind * sc * 0.8 - p.vx) * 0.6 * dt
                + noise.simplex2(p.x * 0.1, t * 0.3 + p.layer as f32) * 2.0 * sc * dt;
            p.vy *= 1.0 - 0.15 * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.age < p.life
        });

        for f in &mut self.flakes {
            let fall = (3.0 + 9.0 * f.d) * u;
            f.x += (self.wind * (0.4 + f.d) + (t * 0.8 + f.ph).sin() * (0.5 + 1.5 * f.d) * u) * dt;
            f.y += fall * dt;
            if f.y > h + 1.0 {
                f.y = -1.0;
                f.x = self.rng.f32() * w;
            }
            if f.x > w + 1.0 {
                f.x -= w + 2.0;
            } else if f.x < -1.0 {
                f.x += w + 2.0;
            }
        }

        if t >= self.next_lantern && self.lantern.is_none() {
            self.on_event(&Event::Trigger("lantern".into()));
        }
        if let Some(l) = &mut self.lantern {
            l.age += dt;
            l.x += l.dir * 2.2 * LAYERS[l.layer].2 * u * dt;
            if l.age > l.life {
                self.lantern = None;
            }
        }
    }

    fn on_event(&mut self, e: &Event) {
        match e {
            Event::Trigger(n) if n == "lantern" => {
                let layer = if self.rng.chance(0.6) { 2 } else { 1 };
                let dir = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
                let w = self.size.w as f32;
                self.lantern = Some(Lantern {
                    layer,
                    x: w * self.rng.range(0.2, 0.8),
                    dir,
                    age: 0.0,
                    life: self.rng.range(14.0, 22.0),
                });
                self.next_lantern = self.t + self.rng.exp(150.0) + 60.0;
            }
            Event::Trigger(n) if n == "gust" => self.gust_t = self.t,
            Event::Shake | Event::Key(_) => self.gust_t = self.t,
            _ => {}
        }
    }

    fn draw(&self, c: &mut Canvas) {
        let (w, h) = (c.fw(), c.fh());
        let u = self.u();
        let t = self.t;
        // Dusk → night over the first ~8 s.
        let night = ease::smoothstep(0.0, 8.0, t);
        let sky_lo = PAL.get(1).lerp(PAL.get(2) * 0.45, night);
        c.vgradient(&[
            (0.0, PAL.get(0)),
            (0.45, PAL.get(0).lerp(sky_lo, 0.35)),
            (0.7, sky_lo),
            (1.0, sky_lo),
        ]);
        // Moon-glow behind the far ridge (no disc: light, not an object).
        let mg_x = w * (0.3 + 0.4 * hash_f32(7, self.hill_seed[0] as u64));
        c.glow(mg_x, h * LAYERS[0].0, h * 0.45, PAL.get(2), 0.22 * night);
        c.glow(mg_x, h * LAYERS[0].0, h * 0.18, PAL.get(3), 0.06 * night);
        // A few stars come out with the night.
        for i in 0..((w * h / 260.0) as u64) {
            let (sx, sy) = (hash_f32(i, 11), hash_f32(i, 12).powf(1.5) * 0.55);
            let b = hash_f32(i, 13).powi(4) * 0.6 * night;
            let tw = 0.75 + 0.25 * self.noise.simplex2(i as f32, t * 0.3);
            c.splat(sx * w, sy * h, PAL.get(3), b * tw, true);
        }

        let snow_lit = PAL.get(3);
        let snow_sh = PAL.get(2);
        let warm = PAL.get(5);
        let smoke = PAL.get(6);
        for layer in 0..3 {
            let depth = layer as f32 / 2.0; // 0 far … 1 near
            let haze = 0.55 * (1.0 - depth);
            let hill_col = snow_sh * (0.32 + 0.22 * depth);
            let hill_col = hill_col.lerp(sky_lo, haze * 0.5);
            let crest = snow_lit * (0.35 + 0.25 * depth);
            // Hills.
            for x in 0..c.w() {
                let yh = self.hill_y(layer, x as f32 + 0.5);
                for y in yh.floor().max(0.0) as i32..c.h() as i32 {
                    let k = ((y as f32 - yh) / (h * 0.3)).clamp(0.0, 1.0);
                    let cov = (y as f32 + 1.0 - yh).clamp(0.0, 1.0);
                    c.over(x as i32, y, hill_col.lerp(hill_col * 0.55, k), cov);
                }
                // Moonlit crest.
                c.over(x as i32, yh.floor() as i32, crest, 0.22);
            }
            // Smoke behind this layer's cabins.
            for p in self.puffs.iter().filter(|p| p.layer == layer) {
                let k = p.age / p.life;
                let r = p.r * (1.0 + 3.5 * k);
                let a = 0.18 * ease::bump(k.min(0.999) * 0.8 + 0.1) * (0.6 + 0.4 * depth);
                c.glow(p.x, p.y, r * 1.8, smoke.lerp(sky_lo, haze), a);
            }
            // Pines.
            let pine_col = Rgb::hex(0x0c1418).lerp(sky_lo, haze * 0.6);
            for p in self.pines.iter().filter(|p| p.layer == layer) {
                let base = self.hill_y(layer, p.x) + 1.0 * u;
                let top = base - p.h;
                for y in top.floor() as i32..base as i32 {
                    let r = ((y as f32 + 0.5 - top) / p.h).clamp(0.0, 1.0);
                    let tier = (r * 4.0).fract();
                    let half = p.h * 0.26 * r.powf(0.8) * (0.6 + 0.4 * tier) + 0.3;
                    c.hspan(y, p.x - half, p.x + half, pine_col, 1.0);
                    if layer == 2 && tier > 0.8 && r < 0.75 {
                        c.hspan(y, p.x - half, p.x - half * 0.3, snow_lit * 0.45, 0.6);
                    }
                }
            }
            // Cabins.
            let sc = LAYERS[layer].2 * u;
            let wall = PAL.get(4).lerp(sky_lo, haze * 0.5);
            for cab in self.cabins.iter().filter(|c| c.layer == layer) {
                let ground = self.hill_y(layer, cab.x) + 1.5 * sc;
                let (x0, x1) = (cab.x - cab.w * 0.5, cab.x + cab.w * 0.5);
                let top = ground - cab.h;
                c.fill_rect(x0, top, x1, ground, wall, 1.0);
                // Chimney.
                if let Some(cx) = cab.chimney {
                    let chx = x0 + cx * cab.w;
                    let ctop = self.chimney_top(layer, chx);
                    c.fill_rect(chx - 1.0 * sc, ctop, chx + 1.0 * sc, top, wall, 1.0);
                    c.fill_rect(
                        chx - 1.2 * sc,
                        ctop - 0.6 * sc,
                        chx + 1.2 * sc,
                        ctop,
                        snow_lit * 0.7,
                        0.8,
                    );
                }
                // Gable roof with a snow blanket.
                let over = cab.w * 0.12;
                let peak = top - cab.roof;
                let mut y = peak.floor();
                while y < top {
                    let k = ((y + 0.5 - peak) / cab.roof).clamp(0.0, 1.0);
                    let half = (cab.w * 0.5 + over) * k;
                    let snow_k = 0.55 + 0.35 * (1.0 - k);
                    c.hspan(
                        y as i32,
                        cab.x - half,
                        cab.x + half,
                        snow_sh.lerp(snow_lit, snow_k) * (0.45 + 0.35 * depth),
                        1.0,
                    );
                    y += 1.0;
                }
                // Windows: warm, with a soft spill onto the snow.
                for win in &cab.windows {
                    if win.level <= 0.01 {
                        let wx = x0 + win.dx * cab.w;
                        let wy = top + win.dy * cab.h;
                        c.fill_rect(
                            wx - 1.0 * sc,
                            wy - 1.0 * sc,
                            wx + 1.0 * sc,
                            wy + 1.0 * sc,
                            PAL.get(0),
                            0.8,
                        );
                        continue;
                    }
                    let wx = x0 + win.dx * cab.w;
                    let wy = top + win.dy * cab.h;
                    let flick = 0.92 + 0.08 * self.noise.simplex2(wx * 0.3, t * 0.6);
                    let lv = win.level * flick;
                    c.fill_rect(
                        wx - 1.0 * sc,
                        wy - 1.0 * sc,
                        wx + 1.0 * sc,
                        wy + 1.0 * sc,
                        warm * (0.4 + 0.6 * lv),
                        1.0,
                    );
                    c.glow(wx, wy, 3.5 * sc, warm, 0.09 * lv);
                    if layer > 0 {
                        c.glow(wx, ground + 1.5 * sc, 3.5 * sc, warm, 0.025 * lv);
                    }
                }
            }
            // Lantern walker on this layer.
            if let Some(l) = &self.lantern
                && l.layer == layer
            {
                let sc = LAYERS[layer].2 * u;
                let a =
                    ease::smoothstep(0.0, 1.5, l.age) * ease::smoothstep(0.0, 1.5, l.life - l.age);
                let gy = self.hill_y(layer, l.x);
                let bob = (l.age * 5.0).sin().abs() * 0.3 * sc;
                c.fill_rect(
                    l.x - 0.5 * sc,
                    gy - 3.4 * sc - bob,
                    l.x + 0.5 * sc,
                    gy,
                    PAL.get(4),
                    a,
                );
                let (lx, ly) = (l.x + l.dir * 0.9 * sc, gy - 1.6 * sc - bob);
                c.glow(lx, ly, 5.0 * sc, warm, 0.12 * a);
                c.splat(lx, ly, warm, 0.9 * a, true);
            }
        }

        // Falling snow over everything.
        for f in &self.flakes {
            let b = 0.08 + 0.55 * f.d * f.d;
            c.splat(f.x, f.y, snow_lit, b, true);
        }
        c.bloom(0.4, (1.5 * u).max(1.0) as usize, 0.3);
        let fade = ease::smoothstep(0.0, 1.2, t);
        if fade < 1.0 {
            c.scale(fade);
        }
    }
}

impl Village {
    fn chimney_top(&self, layer: usize, x: f32) -> f32 {
        // Chimney top sits a little above the roof line at x.
        let u = self.u();
        let sc = LAYERS[layer].2 * u;
        let cab = self
            .cabins
            .iter()
            .filter(|c| c.layer == layer)
            .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()));
        match cab {
            Some(c) => {
                let ground = self.hill_y(layer, c.x) + 1.5 * sc;
                let top = ground - c.h;
                let k = 1.0 - ((x - c.x).abs() / (c.w * 0.5 + c.w * 0.12)).min(1.0);
                top - c.roof * k - 2.0 * sc
            }
            None => self.hill_y(layer, x),
        }
    }
}
