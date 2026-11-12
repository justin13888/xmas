//! Easing curves and small scalar helpers. All take/return t in 0..1 unless noted.

use std::f32::consts::PI;

#[inline]
pub fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Inverse lerp, clamped: where `v` sits between `a` and `b`.
#[inline]
pub fn unlerp(a: f32, b: f32, v: f32) -> f32 {
    if (b - a).abs() < f32::EPSILON {
        0.0
    } else {
        clamp01((v - a) / (b - a))
    }
}

/// Map `v` from [a0, a1] to [b0, b1], clamped.
#[inline]
pub fn remap(v: f32, a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    lerp(b0, b1, unlerp(a0, a1, v))
}

#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = unlerp(e0, e1, x);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn smootherstep(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
pub fn in_quad(t: f32) -> f32 {
    let t = clamp01(t);
    t * t
}
#[inline]
pub fn out_quad(t: f32) -> f32 {
    let t = clamp01(t);
    1.0 - (1.0 - t) * (1.0 - t)
}
#[inline]
pub fn in_out_quad(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}
#[inline]
pub fn in_cubic(t: f32) -> f32 {
    clamp01(t).powi(3)
}
#[inline]
pub fn out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - clamp01(t)).powi(3)
}
#[inline]
pub fn in_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}
#[inline]
pub fn in_out_sine(t: f32) -> f32 {
    -((PI * clamp01(t)).cos() - 1.0) / 2.0
}
#[inline]
pub fn out_expo(t: f32) -> f32 {
    let t = clamp01(t);
    if t >= 1.0 {
        1.0
    } else {
        1.0 - 2f32.powf(-10.0 * t)
    }
}

/// 0 → 1 → 0 bump over t in 0..1 (smooth).
#[inline]
pub fn bump(t: f32) -> f32 {
    let t = clamp01(t);
    (PI * t).sin().powi(2)
}

/// Attack / hold / release envelope evaluated at `t` seconds.
#[derive(Clone, Copy, Debug)]
pub struct Envelope {
    pub attack: f32,
    pub hold: f32,
    pub release: f32,
}

impl Envelope {
    pub fn at(&self, t: f32) -> f32 {
        if t < 0.0 {
            0.0
        } else if t < self.attack {
            in_out_sine(t / self.attack)
        } else if t < self.attack + self.hold {
            1.0
        } else {
            1.0 - in_out_sine((t - self.attack - self.hold) / self.release.max(1e-6))
        }
    }
    pub fn total(&self) -> f32 {
        self.attack + self.hold + self.release
    }
}

/// Critically-damped spring toward a target (frame-rate independent smoothing).
#[inline]
pub fn approach(current: f32, target: f32, rate: f32, dt: f32) -> f32 {
    target + (current - target) * (-rate * dt).exp()
}
