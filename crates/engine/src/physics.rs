//! Tiny 2D circle physics: gravity, walls, bounce, friction and stable stacking
//! (position-based correction with a few relaxation iterations, plus sleeping).

#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    /// Inverse mass (0 = static).
    pub inv_m: f32,
    pub restitution: f32,
    pub asleep: bool,
    /// Accumulated rotation (radians), for drawing spin.
    pub angle: f32,
    pub spin: f32,
}

impl Body {
    pub fn new(x: f32, y: f32, r: f32) -> Self {
        Self {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            r,
            inv_m: 1.0 / (r * r).max(1e-3),
            restitution: 0.35,
            asleep: false,
            angle: 0.0,
            spin: 0.0,
        }
    }
    pub fn speed2(&self) -> f32 {
        self.vx * self.vx + self.vy * self.vy
    }
}

#[derive(Clone, Debug)]
pub struct World {
    pub bodies: Vec<Body>,
    pub gravity: f32,
    /// Container: x in [left, right], floor at `floor` (y grows downward).
    pub left: f32,
    pub right: f32,
    pub floor: f32,
    pub iterations: usize,
    pub damping: f32,
}

impl World {
    pub fn new(left: f32, right: f32, floor: f32) -> Self {
        Self {
            bodies: Vec::new(),
            gravity: 60.0,
            left,
            right,
            floor,
            iterations: 6,
            damping: 0.995,
        }
    }

    pub fn wake_all(&mut self) {
        for b in &mut self.bodies {
            b.asleep = false;
        }
    }

    pub fn step(&mut self, dt: f32) {
        // Integrate.
        for b in &mut self.bodies {
            if b.asleep || b.inv_m == 0.0 {
                continue;
            }
            b.vy += self.gravity * dt;
            b.vx *= self.damping;
            b.vy *= self.damping;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.angle += b.spin * dt;
            b.spin *= 0.99;
        }
        // Resolve contacts.
        let n = self.bodies.len();
        for _ in 0..self.iterations {
            for i in 0..n {
                for j in (i + 1)..n {
                    let (a, b) = pair(&mut self.bodies, i, j);
                    collide(a, b);
                }
            }
            for b in &mut self.bodies {
                if b.inv_m == 0.0 {
                    continue;
                }
                if b.y + b.r > self.floor {
                    b.y = self.floor - b.r;
                    if b.vy > 0.0 {
                        b.vy = if b.vy > 8.0 {
                            -b.vy * b.restitution
                        } else {
                            0.0
                        };
                        b.vx *= 0.9;
                        b.spin = b.vx / b.r.max(0.1);
                    }
                }
                if b.x - b.r < self.left {
                    b.x = self.left + b.r;
                    b.vx = b.vx.abs() * b.restitution;
                }
                if b.x + b.r > self.right {
                    b.x = self.right - b.r;
                    b.vx = -b.vx.abs() * b.restitution;
                }
            }
        }
        // Sleep resting bodies (prevents jitter when stacked).
        for b in &mut self.bodies {
            if b.speed2() < 0.5 && b.y + b.r >= self.floor - 0.01 - 3.0 * b.r {
                b.vx *= 0.8;
            }
            if b.speed2() < 0.02 {
                b.vx = 0.0;
                b.vy = 0.0;
                b.asleep = true;
            }
        }
    }
}

fn pair(v: &mut [Body], i: usize, j: usize) -> (&mut Body, &mut Body) {
    let (l, r) = v.split_at_mut(j);
    (&mut l[i], &mut r[0])
}

fn collide(a: &mut Body, b: &mut Body) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let rr = a.r + b.r;
    let d2 = dx * dx + dy * dy;
    if d2 >= rr * rr || d2 < 1e-9 {
        return;
    }
    let im = a.inv_m + b.inv_m;
    if im == 0.0 {
        return;
    }
    let d = d2.sqrt();
    let (nx, ny) = (dx / d, dy / d);
    let pen = rr - d;
    // Positional correction.
    let corr = pen / im * 0.8;
    a.x -= nx * corr * a.inv_m;
    a.y -= ny * corr * a.inv_m;
    b.x += nx * corr * b.inv_m;
    b.y += ny * corr * b.inv_m;
    // Velocity impulse.
    let rvx = b.vx - a.vx;
    let rvy = b.vy - a.vy;
    let vn = rvx * nx + rvy * ny;
    if vn < 0.0 {
        let e = a.restitution.min(b.restitution);
        let j = -(1.0 + e) * vn / im;
        a.vx -= j * nx * a.inv_m;
        a.vy -= j * ny * a.inv_m;
        b.vx += j * nx * b.inv_m;
        b.vy += j * ny * b.inv_m;
        if j.abs() > 2.0 {
            a.asleep = false;
            b.asleep = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_settle_on_floor_without_overlap() {
        let mut w = World::new(0.0, 40.0, 100.0);
        for i in 0..12 {
            w.bodies.push(Body::new(
                5.0 + (i % 6) as f32 * 6.0,
                10.0 - i as f32 * 8.0,
                3.0,
            ));
        }
        for _ in 0..60 * 20 {
            w.step(1.0 / 60.0);
        }
        for b in &w.bodies {
            assert!(b.y + b.r <= 100.01, "below floor");
            assert!(b.x - b.r >= -0.01 && b.x + b.r <= 40.01);
        }
        for i in 0..w.bodies.len() {
            for j in i + 1..w.bodies.len() {
                let (a, b) = (w.bodies[i], w.bodies[j]);
                let d = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
                assert!(d > a.r + b.r - 0.6, "overlap {d}");
            }
        }
    }
}
