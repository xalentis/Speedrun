//! What the road is made of at a given distance. Only some stages use this;
//! for the others the whole road is tarmac.

use crate::rng::Rng;
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Surface {
    Tarmac,
    Dirt,
    Flood,
}

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static SEED: Cell<u64> = const { Cell::new(1) };
}

/// Length of one stretch, in world pixels.
pub const SEG: f32 = 640.0;

pub fn set(enabled: bool, seed: u64) {
    ON.with(|o| o.set(enabled));
    SEED.with(|s| s.set(seed));
}

pub fn enabled() -> bool {
    ON.with(|o| o.get())
}

pub fn segment(k: i64) -> Surface {
    if !enabled() || k <= 1 {
        return Surface::Tarmac;
    }
    let finish = (crate::consts::LEVEL_LENGTH_M * crate::consts::PX_PER_M / SEG) as i64;
    if k >= finish - 1 {
        return Surface::Tarmac;
    }
    let seed = SEED.with(|s| s.get());
    let mut r = Rng::from_parts(k, seed ^ 0x5F4C);
    // Runs of the same surface are common, so stretches feel like stretches.
    match r.range_i(0, 99) {
        0..=47 => Surface::Tarmac,
        48..=79 => Surface::Dirt,
        _ => Surface::Flood,
    }
}

pub fn at(y: f32) -> Surface {
    segment((y / SEG).floor() as i64)
}
