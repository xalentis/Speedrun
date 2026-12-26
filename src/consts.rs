//! Tunable constants shared across the game. Everything spatial is in
//! "virtual pixels" at the fixed 1280x720 virtual resolution.

use macroquad::prelude::*;

pub const VW: f32 = 1280.0;
pub const VH: f32 = 720.0;

pub const LANES: usize = 3;
pub const ROAD_W: f32 = 480.0;
pub const ROAD_X: f32 = (VW - ROAD_W) / 2.0;
pub const LANE_W: f32 = ROAD_W / LANES as f32;
pub const GUTTER_W: f32 = 6.0;
pub const KERB_W: f32 = 14.0;
pub const PAVE_W: f32 = 92.0;
/// Outer edge of the pavement on each side; the car can never go past this.
pub const LEFT_LIMIT: f32 = ROAD_X - GUTTER_W - KERB_W - PAVE_W;
pub const RIGHT_LIMIT: f32 = ROAD_X + ROAD_W + GUTTER_W + KERB_W + PAVE_W;

/// Scroll speed in virtual pixels per second for each km/h of car speed.
pub const PX_PER_KMH: f32 = 5.0;
/// Derived: world pixels per real metre of distance travelled.
pub const PX_PER_M: f32 = PX_PER_KMH * 3.6;

pub const LEVEL_LENGTH_M: f32 = 10_000.0;
pub const MAX_SPEED: f32 = 120.0;
pub const NITRO_SPEED: f32 = 160.0;
pub const NITRO_SECONDS: f32 = 5.0;

pub const DT: f32 = 1.0 / 120.0;
pub const CHUNK_H: f32 = 640.0;
/// Extra width baked on each side of a chunk so curves never show an edge.
pub const XMARGIN: f32 = 360.0;
/// Height of one sheared strip when drawing a curved chunk.
pub const STRIP_H: f32 = 8.0;

/// Direction shadows fall (sun from the upper left).
pub const SHADOW_OFFSET: Vec2 = Vec2::new(12.0, 16.0);
pub const SHADOW_ALPHA: f32 = 0.38;

/// Render-target textures come out of the GPU upside down relative to screen
/// space; every baked texture is drawn with this flip.
pub const RT_FLIP: bool = true;
