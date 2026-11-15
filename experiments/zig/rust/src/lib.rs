//! Safe wrapper over the Zig Reiter CA (C ABI).
use std::ffi::c_void;

unsafe extern "C" {
    fn xz_new(alpha: f32, beta: f32, gamma: f32) -> *mut c_void;
    fn xz_step(c: *mut c_void, n: u32);
    fn xz_radius(c: *const c_void) -> i32;
    fn xz_steps(c: *const c_void) -> u32;
    fn xz_frozen_at(c: *const c_void, q: i32, r: i32) -> u32;
    fn xz_free(c: *mut c_void);
}

pub struct ZigCrystal(*mut c_void);

impl ZigCrystal {
    pub fn new(alpha: f32, beta: f32, gamma: f32) -> Self {
        let p = unsafe { xz_new(alpha, beta, gamma) };
        assert!(!p.is_null(), "zig allocation failed");
        ZigCrystal(p)
    }
    pub fn step(&mut self, n: u32) {
        unsafe { xz_step(self.0, n) }
    }
    pub fn radius(&self) -> i32 {
        unsafe { xz_radius(self.0) }
    }
    pub fn steps(&self) -> u32 {
        unsafe { xz_steps(self.0) }
    }
    pub fn frozen_at(&self, q: i32, r: i32) -> u32 {
        unsafe { xz_frozen_at(self.0, q, r) }
    }
}

impl Drop for ZigCrystal {
    fn drop(&mut self) {
        unsafe { xz_free(self.0) }
    }
}
