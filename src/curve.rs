//! The road's horizontal wander. Everything in the game lives in
//! road-relative coordinates; this module says how far the road has drifted
//! sideways at a given distance, and the renderer shears the world by it.

use crate::rng::Rng;
use std::cell::Cell;

thread_local! {
    static SEED: Cell<u64> = const { Cell::new(1) };
    static AMP: Cell<f32> = const { Cell::new(200.0) };
}

/// Length of one bend, in world pixels.
const SEG: f32 = 1700.0;

pub fn set(seed: u64, amp: f32) {
    SEED.with(|s| s.set(seed));
    AMP.with(|a| a.set(amp));
}

/// Target offset at control point `k`. The first stretch and the finish are straight.
fn control(k: i64) -> f32 {
    if k <= 1 {
        return 0.0;
    }
    let finish = (crate::consts::LEVEL_LENGTH_M * crate::consts::PX_PER_M / SEG) as i64;
    if k >= finish - 1 {
        return 0.0;
    }
    let seed = SEED.with(|s| s.get());
    let amp = AMP.with(|a| a.get());
    let mut r = Rng::from_parts(k, seed ^ 0xC0A5E);
    if r.chance(0.2) {
        return 0.0;
    }
    let v = r.range(-1.0, 1.0);
    v * v * v.signum() * amp
}

/// Sideways displacement of the road centre at world y.
pub fn offset(y: f32) -> f32 {
    let k = (y / SEG).floor();
    let t = (y / SEG - k).clamp(0.0, 1.0);
    let s = t * t * (3.0 - 2.0 * t);
    let (a, b) = (control(k as i64), control(k as i64 + 1));
    a + (b - a) * s
}

/// d offset / d y.
pub fn slope(y: f32) -> f32 {
    (offset(y + 2.0) - offset(y - 2.0)) / 4.0
}

/// Heading of the road at y, as a clockwise rotation from straight up.
pub fn angle(y: f32) -> f32 {
    slope(y).atan()
}
