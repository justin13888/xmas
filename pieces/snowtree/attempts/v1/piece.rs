//! Snowtree v1: snow falls in the dark but only settles on an invisible tree, which
//! appears flake by flake. Lights bloom bottom-up in slow waves, the star kindles,
//! the tree glows a while, then a gust shakes the snow off and a new tree begins.

use engine::prelude::*;

const PAL: Palette = Palette(&[
    0x04060a, // 0 night
    0xe4eaf0, // 1 snow
    0x5b6f8c, // 2 snow shadow
    0x10261f, // 3 pine (barely there)
    0xeeb15e, // 4 amber light
    0xb9503f, // 5 ember red light
    0xf5dc9c, // 6 star gold
]);

const REVEAL: f32 = 7.5;
const LIGHTS: f32 = 4.5;
const GLOW: f32 = 28.0;
const SHAKE: f32 = 6.0;
const REST: f32 = 2.5;

#[derive(Clone, Copy)]
struct Flake {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    depth: f32,
    phase: f32,
    /// Collides with the tree (mid layer) or is pure atmosphere.
    sticky: bool,
}

struct Light {
    x: f32,
    y: f32,
    on_at: f32,
    color: Rgb,
    phase: f32,
}

struct Tree {
    /// 0 outside, 1 top surface (catches), 0.06 interior.
    catch: Field,
    /// Accumulated snow 0..1.
    snow: Field,
    lights: Vec<Light>,
    top: (f32, f32),
    bbox: (usize, usize, usize, usize),
}

pub struct SnowTree {
    size: Size,
    rng: Rng,
    noise: Noise,
    t: f32,
    tl: Timeline,
    tree: Tree,
    flakes: Vec<Flake>,
    loose: Pool<Flake>,
    builders: Pool<Flake>,
    wind: f32,
    gust_dir: f32,
}

impl SnowTree {
    fn u(&self) -> f32 {
        self.size.h as f32 / 160.0
    }

    fn build_tree(&mut self) {
        let (w, h) = (self.size.w, self.size.h);
        let (fw, fh) = (w as f32, h as f32);
        let u = self.u();
        let rng = &mut self.rng;
        let noise = &self.noise;
        let height = fh * rng.range(0.52, 0.66);
        let base = fh * 0.86;
        let top = base - height;
        let width = (height * rng.range(0.52, 0.7)).min(fw * 0.9);
        let tiers = rng.range_i(4, 8) as usize;
        let lean = rng.signed() * 0.07;
        let cx0 = fw * 0.5 + rng.signed() * fw * 0.04;
        let droop = rng.range(0.15, 0.4);
        let nseed = rng.range(0.0, 100.0);
        let cx_at = |y: f32| cx0 + lean * (base - y);

        let mut mask = Field::new(w, h);
        // Tiers overlap: tier i spans [ti, bi], wider as it goes down.
        for i in 0..tiers {
            let f0 = i as f32 / tiers as f32;
            let f1 = (i + 1) as f32 / tiers as f32;
            let ti = top + height * (f0 * 0.92 - if i == 0 { 0.0 } else { 0.06 });
            let bi = top + height * (f1 * 0.92 + 0.02);
            let wi = width * 0.5 * (0.25 + 0.75 * f1.powf(0.9));
            for y in ti.max(0.0) as usize..(bi + wi * droop).min(fh - 1.0) as usize {
                let yf = y as f32 + 0.5;
                let cx = cx_at(yf);
                let r = ((yf - ti) / (bi - ti)).clamp(0.0, 1.0);
                for x in (cx - wi - 2.0).max(0.0) as usize..(cx + wi + 2.0).min(fw - 1.0) as usize {
                    let dx = (x as f32 + 0.5 - cx) / wi;
                    if dx.abs() > 1.0 {
                        continue;
                    }
                    // Branch tips droop toward the outside; ragged edge from noise.
                    let jag =
                        1.0 + 0.16 * noise.simplex2(x as f32 * 0.35 / u + nseed, i as f32 * 3.1);
                    let edge = r.powf(0.85) * jag;
                    let bottom = bi + droop * wi * dx.abs().powi(2) * 0.6;
                    if dx.abs() <= edge && yf <= bottom {
                        mask.v[y * w + x] = 1.0;
                    }
                }
            }
        }
        // Trunk stub.
        let tw = (width * 0.05).max(1.0);
        for y in (base - height * 0.05) as usize..(base + height * 0.06).min(fh - 1.0) as usize {
            let cx = cx_at(y as f32);
            for x in (cx - tw).max(0.0) as usize..(cx + tw).min(fw - 1.0) as usize {
                mask.v[y * w + x] = 0.5;
            }
        }
        // Branch shelves: drooping curves inside each tier where snow can rest.
        let mut shelf = Field::new(w, h);
        for i in 0..tiers {
            let f0 = i as f32 / tiers as f32;
            let f1 = (i + 1) as f32 / tiers as f32;
            let ti = top + height * f0 * 0.92;
            let bi = top + height * (f1 * 0.92 + 0.02);
            let nb = rng.range_i(2, 5);
            for j in 0..nb {
                let yj = ti + (bi - ti) * (j as f32 + 0.8) / (nb as f32 + 0.6);
                let cx = cx_at(yj);
                let hw = width * 0.5;
                let sd = rng.range(0.0, 100.0);
                let mut x = (cx - hw).max(0.0);
                while x < (cx + hw).min(fw - 1.0) {
                    let dx = (x - cx) / hw;
                    let y = yj + droop * hw * dx * dx * 0.35;
                    let (xi, yi) = (x as usize, y as usize);
                    if yi < h
                        && mask.v[yi * w + xi] >= 1.0
                        && noise.simplex2(x * 0.25 / u + sd, sd) > -0.35
                    {
                        shelf.v[yi * w + xi] = 1.0;
                    }
                    x += 0.5;
                }
            }
        }
        // Catch map: top surfaces and shelves catch, interiors rarely, trunk barely.
        let mut catch = Field::new(w, h);
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for y in 0..h {
            for x in 0..w {
                let m = mask.v[y * w + x];
                if m <= 0.0 {
                    continue;
                }
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
                let above = if y > 0 { mask.v[(y - 1) * w + x] } else { 0.0 };
                catch.v[y * w + x] = if m < 1.0 {
                    0.01
                } else if above <= 0.0 || shelf.v[y * w + x] > 0.0 {
                    1.0
                } else {
                    0.12
                };
            }
        }
        // Lights: rejection-sample spaced points inside the canopy, lit bottom-up.
        let mut lights: Vec<Light> = Vec::new();
        let n = (width * height / (130.0 * u * u)).clamp(8.0, 50.0) as usize;
        let min_d = (width * height / n as f32).sqrt() * 0.7;
        let palette = [
            PAL.get(6),
            PAL.get(6),
            PAL.get(6),
            PAL.get(6),
            PAL.get(4),
            PAL.get(4),
            PAL.get(4),
            PAL.get(5),
        ];
        let mut tries = 0;
        while lights.len() < n && tries < n * 60 {
            tries += 1;
            let x = rng.range(x0 as f32, x1 as f32 + 1.0);
            let y = rng.range(top + height * 0.08, base - height * 0.04);
            let (xi, yi) = (x as usize, y as usize);
            if xi >= w || yi >= h || mask.v[yi * w + xi] < 1.0 {
                continue;
            }
            if lights.iter().any(|l| (l.x - x).hypot(l.y - y) < min_d) {
                continue;
            }
            let rel = 1.0 - (y - top) / height; // 0 bottom … 1 top
            lights.push(Light {
                x,
                y,
                on_at: rel * LIGHTS * 0.8 + rng.range(0.0, 0.5),
                color: *rng.pick(&palette),
                phase: rng.range(0.0, 50.0),
            });
        }
        self.tree = Tree {
            catch,
            snow: Field::new(w, h),
            lights,
            top: (cx_at(top), top),
            bbox: (x0, y0, x1.max(x0), y1.max(y0)),
        };
    }

    fn spawn_flake(rng: &mut Rng, w: f32, h: f32, anywhere: bool) -> Flake {
        let depth = rng.f32();
        let sticky = rng.chance(0.7);
        Flake {
            x: rng.f32() * w,
            y: if anywhere { rng.f32() * h } else { -2.0 },
            vx: 0.0,
            vy: 0.0,
            depth: if sticky {
                0.55 + 0.3 * depth
            } else {
                depth * 0.5
            },
            phase: rng.range(0.0, std::f32::consts::TAU),
            sticky,
        }
    }

    fn deposit(&mut self, x: f32, y: f32) {
        let u = self.u();
        let w = self.size.w;
        let (xi, yi) = (x as i32, y as i32);
        let catch = &self.tree.catch;
        let snow = &mut self.tree.snow;
        let h = self.size.h as i32;
        let mut add = |px: i32, py: i32, a: f32| {
            if catch.get(px, py) > 0.0 {
                let i = py as usize * w + px as usize;
                let over = (snow.v[i] + a - 1.0).max(0.0);
                snow.v[i] = (snow.v[i] + a).min(1.0);
                // Full: the excess piles on top (snow sits above the branch).
                if over > 0.0 && py > 0 && py < h {
                    let j = (py - 1) as usize * w + px as usize;
                    snow.v[j] = (snow.v[j] + over * 0.8).min(0.85);
                }
            }
        };
        if catch.get(xi, yi) >= 1.0 {
            // Spread along the branch's top surface, following it ±1 row.
            let k = (3.0 * u).round() as i32;
            let amt = self.rng.range(0.35, 0.6);
            for dir in [-1, 1] {
                let mut py = yi;
                for step in 0..=k {
                    let px = xi + dir * step;
                    let found = [py, py - 1, py + 1]
                        .into_iter()
                        .find(|&yy| catch.get(px, yy) >= 1.0);
                    match found {
                        Some(yy) => py = yy,
                        None => break,
                    }
                    if step == 0 && dir == 1 {
                        continue;
                    }
                    add(px, py, amt * (1.0 - step as f32 / (k as f32 + 1.0)));
                }
            }
        } else {
            add(xi, yi, 0.5);
            let side = if self.rng.chance(0.5) { 1 } else { -1 };
            add(xi + side, yi, 0.2);
        }
    }

    fn snowfall_rate(&self) -> f32 {
        match self.tl.at().name {
            "reveal" => 1.0,
            "lights" => 0.55,
            "glow" => 0.3,
            "shake" => 0.15,
            _ => 0.2,
        }
    }
}

impl Piece for SnowTree {
    fn meta() -> Meta {
        Meta {
            name: "snowtree",
            title: "Snow reveals the tree",
            tagline: "Snow settles on a tree that isn't there, until it is",
            mode: Mode::Half,
            palette: PAL,
            triggers: &["shake"],
            clip_offset: 0.0,
            clip_events: &[],
        }
    }

    fn new(seed: u64, size: Size) -> Self {
        let rng = Rng::new(seed);
        let mut s = SnowTree {
            size,
            rng,
            noise: Noise::new(seed),
            t: 0.0,
            tl: Timeline::new(
                &[
                    ("reveal", REVEAL),
                    ("lights", LIGHTS),
                    ("glow", GLOW),
                    ("shake", SHAKE),
                    ("rest", REST),
                ],
                true,
            ),
            tree: Tree {
                catch: Field::new(1, 1),
                snow: Field::new(1, 1),
                lights: Vec::new(),
                top: (0.0, 0.0),
                bbox: (0, 0, 0, 0),
            },
            flakes: Vec::new(),
            loose: Pool::new(6000),
            builders: Pool::new(400),
            wind: 0.0,
            gust_dir: 1.0,
        };
        s.build_tree();
        let (w, h) = (size.w as f32, size.h as f32);
        let n = ((w * h) / 100.0).clamp(30.0, 3000.0) as usize;
        s.flakes = (0..n)
            .map(|_| Self::spawn_flake(&mut s.rng, w, h, true))
            .collect();
        s
    }

    fn resize(&mut self, size: Size) {
        let old = self.size;
        self.size = size;
        for f in &mut self.flakes {
            f.x *= size.w as f32 / old.w as f32;
            f.y *= size.h as f32 / old.h as f32;
        }
        let snow = std::mem::replace(&mut self.tree.snow, Field::new(1, 1));
        self.build_tree();
        // Carry the accumulated snow over, rescaled.
        for y in 0..size.h {
            for x in 0..size.w {
                let sx = (x * old.w / size.w.max(1)) as i32;
                let sy = (y * old.h / size.h.max(1)) as i32;
                if self.tree.catch.v[y * size.w + x] > 0.0 {
                    self.tree.snow.v[y * size.w + x] = snow.get(sx, sy);
                }
            }
        }
        self.loose.clear();
    }

    fn update(&mut self, tk: &Tick) {
        let dt = tk.dt;
        self.t += dt;
        let prev_cycle = self.tl.cycles;
        self.tl.advance(dt);
        if self.tl.cycles != prev_cycle {
            self.build_tree();
        }
        let at = self.tl.at();
        let (w, h) = (self.size.w as f32, self.size.h as f32);
        let u = self.u();
        let t = self.t;

        // Wind: calm drift; a gust during the shake.
        let gust = if at.name == "shake" {
            ease::bump((at.secs / SHAKE).min(1.0) * 0.9 + 0.05)
        } else {
            0.0
        };
        self.wind =
            (1.5 + 2.0 * self.noise.fbm2(t * 0.07, 1.7, 2)) * u + gust * 26.0 * u * self.gust_dir;

        let rate = self.snowfall_rate();
        let ground = h * 0.95;
        let mut deposits = Vec::new();
        for i in 0..self.flakes.len() {
            let f = &mut self.flakes[i];
            let fall = (6.0 + 22.0 * f.depth) * u;
            let wob = (t * (0.6 + f.depth) + f.phase).sin() * (2.0 + 4.0 * f.depth) * u;
            f.x += (self.wind * (0.3 + f.depth) + wob) * dt;
            f.y += fall * dt;
            if f.sticky && (at.name == "reveal" || at.name == "lights" || at.name == "glow") {
                let c = self.tree.catch.get(f.x as i32, f.y as i32);
                if c > 0.0 && self.rng.f32() < c * 0.7 {
                    deposits.push((f.x, f.y));
                    f.y = h + 10.0;
                }
            }
            let f = &mut self.flakes[i];
            if f.y > ground + f.depth * (h - ground) || f.x < -4.0 || f.x > w + 4.0 {
                // Respawn at the top. Lighter snowfall = some flakes wait off-screen.
                *f = Self::spawn_flake(&mut self.rng, w, h, false);
                if !self.rng.chance(rate) {
                    f.y = -self.rng.range(5.0, h * 0.6);
                }
                if self.wind.abs() > 12.0 * u {
                    f.x = if self.wind > 0.0 { -2.0 } else { w + 2.0 };
                    f.y = self.rng.f32() * h * 0.8;
                }
            }
        }
        // Builders: the snowfall thickens over the tree while it forms.
        let building = at.name == "reveal" || (at.name == "lights" && at.secs < 2.0);
        if building {
            let ramp = if at.name == "reveal" {
                ease::smoothstep(0.0, 2.5, at.secs)
            } else {
                1.0
            };
            let target = (self.builders.capacity() as f32).min(w * h / 72.0 * ramp) as usize;
            let (bx0, _, bx1, _) = self.tree.bbox;
            let span = (bx1 - bx0) as f32;
            while self.builders.len() < target {
                let mut f = Self::spawn_flake(&mut self.rng, w, h, false);
                f.x = bx0 as f32 - span * 0.15 + self.rng.f32() * span * 1.3;
                f.y = -self.rng.range(0.0, h * 0.5);
                f.depth = self.rng.range(0.55, 0.85);
                f.sticky = true;
                self.builders.spawn(f);
            }
        }
        let catch = &self.tree.catch;
        let rng = &mut self.rng;
        let wind = self.wind;
        self.builders.update(|f| {
            let fall = (9.0 + 18.0 * f.depth) * u;
            let wob = (t * (0.6 + f.depth) + f.phase).sin() * 3.0 * u;
            f.x += (wind * (0.3 + f.depth) + wob) * dt;
            f.y += fall * dt;
            let c = catch.get(f.x as i32, f.y as i32);
            if c > 0.0 && rng.f32() < c * 0.8 {
                deposits.push((f.x, f.y));
                return false;
            }
            f.y < h + 2.0
        });
        for (x, y) in deposits {
            self.deposit(x, y);
        }

        // Shake: snow on the windward side lets go first and blows away.
        if at.name == "shake" {
            let (x0, y0, x1, y1) = self.tree.bbox;
            let prog = (at.secs / (SHAKE * 0.8)).min(1.0);
            let span = (x1 - x0).max(1) as f32;
            let wsz = self.size.w;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let i = y * wsz + x;
                    let s = self.tree.snow.v[i];
                    if s <= 0.0 {
                        continue;
                    }
                    let rel = (x - x0) as f32 / span;
                    let side = if self.gust_dir > 0.0 { rel } else { 1.0 - rel };
                    if side < prog * 1.3 - 0.1 && self.rng.chance(0.04) {
                        self.tree.snow.v[i] = 0.0;
                        // Most of it just vanishes into the dark; a few grains drift off.
                        if !self.rng.chance(0.3) {
                            continue;
                        }
                        self.loose.spawn(Flake {
                            x: x as f32,
                            y: y as f32,
                            vx: self.gust_dir * self.rng.range(6.0, 20.0) * u,
                            vy: -self.rng.range(0.0, 4.0) * u,
                            depth: 0.5 + 0.5 * s,
                            phase: 0.0,
                            sticky: false,
                        });
                    }
                }
            }
        }
        let g = 30.0 * u;
        let wind = self.wind;
        self.loose.update(|f| {
            f.vx += (wind - f.vx) * 0.8 * dt;
            f.vy += g * dt * 0.3;
            f.x += f.vx * dt;
            f.y += f.vy * dt;
            f.depth -= dt * 0.3;
            f.depth > 0.0 && f.x > -5.0 && f.x < w + 5.0 && f.y < h + 5.0
        });
        if at.name == "rest" {
            self.tree.snow.fill(0.0);
        }
        if at.name == "glow" && at.secs < dt * 1.5 {
            self.gust_dir = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
        }
    }

    fn on_event(&mut self, e: &Event) {
        if matches!(e, Event::Shake | Event::Key(_) | Event::Trigger(_))
            && (self.tl.is("glow") || self.tl.is("lights"))
        {
            self.tl.jump("shake");
        }
    }

    fn draw(&self, c: &mut Canvas) {
        let (w, h) = (c.w(), c.h());
        let u = self.u();
        let at = self.tl.at();
        c.clear(PAL.get(0));
        let snow_c = PAL.get(1);
        let shadow = PAL.get(2);

        // Light level of the tree lights (0 before, 1 lit, fading during shake).
        let since_lights = match at.name {
            "reveal" => -1.0,
            "lights" => at.secs,
            "glow" => LIGHTS + at.secs,
            "shake" => LIGHTS + GLOW,
            _ => -1.0,
        };
        let fade = match at.name {
            "shake" => 1.0 - ease::smoothstep(0.0, SHAKE * 0.7, at.secs),
            "rest" => 0.0,
            _ => 1.0,
        };

        // Settled snow on the invisible tree. Faint pine shows through once lit.
        let (x0, y0, x1, y1) = self.tree.bbox;
        let pine = PAL.get(3);
        let lit_tree = if since_lights >= 0.0 {
            ease::smoothstep(0.0, LIGHTS, since_lights) * fade
        } else {
            0.0
        };
        for y in y0.saturating_sub(1)..=y1.min(h - 1) {
            for x in x0..=x1.min(w - 1) {
                let i = y * w + x;
                let catch = self.tree.catch.v[i];
                if catch <= 0.0 && self.tree.snow.v[i] <= 0.02 {
                    continue;
                }
                if lit_tree > 0.0 && catch > 0.0 {
                    c.over(x as i32, y as i32, pine, 0.22 * lit_tree);
                }
                let s = self.tree.snow.v[i];
                if s > 0.02 {
                    // Top surfaces bright, interiors in blue shadow.
                    let col = if catch >= 1.0 || catch <= 0.0 {
                        snow_c
                    } else {
                        shadow.lerp(snow_c, 0.55)
                    };
                    c.over(x as i32, y as i32, col, (0.25 + 0.75 * s) * s.sqrt());
                }
            }
        }

        // Lights.
        if since_lights >= 0.0 {
            for l in &self.tree.lights {
                let on = ease::out_cubic((since_lights - l.on_at) / 0.9);
                if on <= 0.0 {
                    continue;
                }
                // Slow breathing plus an upward wave every ~7 s once all are lit.
                let breathe = 0.85 + 0.15 * self.noise.simplex2(l.phase, self.t * 0.25);
                let rel = (l.y - self.tree.top.1) / (h as f32 * 0.6);
                let wave = (((self.t * 0.14) - rel * 0.5).fract() - 0.5).abs();
                let wave = 1.0 + 0.25 * ease::smoothstep(0.4, 0.5, 0.5 - wave);
                let k = on * breathe * wave * fade;
                c.glow(l.x, l.y, 4.0 * u, l.color, 0.06 * k);
                c.glow(l.x, l.y, 1.5 * u, l.color, 0.35 * k);
                c.splat(l.x, l.y, l.color.lerp(Rgb::WHITE, 0.35), 0.9 * k, true);
            }
            // Star: kindles after the top lights.
            let s_on = ease::out_cubic((since_lights - LIGHTS * 0.85) / 1.5) * fade;
            if s_on > 0.0 {
                let (sx, sy) = (self.tree.top.0, self.tree.top.1 - 1.5 * u);
                let gold = PAL.get(6);
                let tw = 0.9 + 0.1 * self.noise.simplex2(9.1, self.t * 0.4);
                let k = s_on * tw;
                c.glow(sx, sy, 14.0 * u, gold, 0.06 * k);
                c.glow(sx, sy, 4.0 * u, gold, 0.5 * k);
                let r = 6.0 * u * k;
                c.stroke(sx - r, sy, sx + r, sy, 0.5 * u, gold, 0.6 * k);
                c.stroke(sx, sy - r, sx, sy + r * 1.1, 0.5 * u, gold, 0.6 * k);
                c.disc(sx, sy, 1.1 * u, gold.lerp(Rgb::WHITE, 0.4), k);
            }
        }

        // Falling snow, back to front.
        for f in &self.flakes {
            let b = 0.06 + 0.6 * f.depth * f.depth;
            c.splat(f.x, f.y, snow_c, b, true);
        }
        for f in self.builders.iter() {
            c.splat(f.x, f.y, snow_c, 0.05 + 0.3 * f.depth * f.depth, true);
        }
        for f in self.loose.iter() {
            c.splat(f.x, f.y, snow_c, 0.4 * f.depth.clamp(0.0, 1.0), true);
        }
    }
}
