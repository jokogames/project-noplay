//! A small random generator and the smooth noise the world moves with. Nothing here needs to be
//! good enough for anything but looking alive.

use bevy::prelude::*;
use std::f32::consts::TAU;

#[derive(Resource)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    /// Uniform in [0, 1).
    pub fn f(&mut self) -> f32 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let x = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
        (x >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.f()
    }

    pub fn angle(&mut self) -> f32 {
        self.f() * TAU
    }
}

/// A smooth wandering value in about [-1, 1], cheap and without a table: a few sines whose
/// frequencies do not divide each other, so it never quite repeats.
pub fn wander(t: f32, seed: f32) -> f32 {
    let a = (t * 0.31 + seed * 3.7).sin();
    let b = (t * 0.173 + seed * 11.3).sin();
    let c = (t * 0.071 + seed * 5.1).sin();
    (a * 0.5 + b * 0.35 + c * 0.25) / 1.1
}

/// The slow current the whole world drifts in, at a world position.
pub fn current(p: Vec2, t: f32) -> Vec2 {
    let x = (p.y * 0.0023 + t * 0.05).sin() + (p.x * 0.0011 - t * 0.03).cos() * 0.5;
    let y = (p.x * 0.0019 - t * 0.04).sin() + (p.y * 0.0013 + t * 0.02).cos() * 0.5;
    Vec2::new(x, y)
}

/// The shortest signed difference between two angles, in radians.
pub fn angle_delta(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI
}

/// Hues in degrees, eased along the shorter way round the color wheel.
pub fn lerp_hue(from: f32, to: f32, t: f32) -> f32 {
    let delta = (to - from + 180.0).rem_euclid(360.0) - 180.0;
    (from + delta * t).rem_euclid(360.0)
}
