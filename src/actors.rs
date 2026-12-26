//! Shared drawing of living things seen from above: people, dogs, crows.
//! Used by ambient street life now and by road obstacles later.

use crate::consts::*;
use crate::util::*;
use macroquad::prelude::*;

/// A person seen from above. `heading` is the direction of travel in
/// radians (0 = +x on screen, -PI/2 = up the road). `phase` drives the walk.
pub fn draw_person(sx: f32, sy: f32, heading: f32, phase: f32, shirt: Color, skin: Color, scale: f32) {
    let s = scale;
    draw_ellipse(sx + SHADOW_OFFSET.x * 0.3, sy + SHADOW_OFFSET.y * 0.3, 7.0 * s, 5.0 * s, 0.0, alpha(BLACK, 0.3));
    let sway = phase.sin() * 0.28;
    let across = heading + std::f32::consts::FRAC_PI_2;
    draw_ellipse(sx, sy, 7.5 * s, 4.2 * s, across + sway, shirt);
    // Arms swing opposite each other.
    let (ax, ay) = across.sin_cos();
    let swing = phase.sin() * 2.5 * s;
    let (fx, fy) = heading.sin_cos();
    draw_circle(sx + ay * 7.0 * s + fy * swing, sy + ax * 7.0 * s + fx * swing, 1.6 * s, skin);
    draw_circle(sx - ay * 7.0 * s - fy * swing, sy - ax * 7.0 * s - fx * swing, 1.6 * s, skin);
    draw_circle(sx, sy, 3.6 * s, skin);
    draw_circle(sx - fy * 0.9 * s, sy - fx * 0.9 * s, 3.0 * s, Color::from_hex(0x1a1410));
}

pub fn draw_dog(sx: f32, sy: f32, heading: f32, phase: f32, coat: Color) {
    draw_ellipse(sx + SHADOW_OFFSET.x * 0.25, sy + SHADOW_OFFSET.y * 0.25, 9.0, 4.0, heading, alpha(BLACK, 0.3));
    let (fy, fx) = heading.sin_cos();
    draw_ellipse(sx, sy, 8.0, 3.6, heading, coat);
    draw_circle(sx + fx * 8.0, sy + fy * 8.0, 2.6, coat);
    draw_circle(sx + fx * 9.5, sy + fy * 9.5, 1.2, Color::from_hex(0x111111));
    let wag = (phase * 2.0).sin() * 0.6;
    let tail = heading + std::f32::consts::PI + wag;
    draw_line(sx - fx * 7.0, sy - fy * 7.0, sx - fx * 7.0 + tail.cos() * 5.0, sy - fy * 7.0 + tail.sin() * 5.0, 1.5, coat);
}

/// A crow in flight: body dot and two flapping wings, with a soft ground shadow.
pub fn draw_crow(sx: f32, sy: f32, heading: f32, flap: f32, scale: f32) {
    let s = scale;
    let (fy, fx) = heading.sin_cos();
    let (py, px) = (fx, -fy); // perpendicular
    let lift = 0.35 + 0.55 * flap.sin().abs();
    let ink = Color::from_hex(0x15120f);
    // Ground shadow, far away because the bird is high up.
    let (shx, shy) = (sx + 70.0, sy + 95.0);
    draw_line(shx - px * 7.0 * s * lift, shy - py * 7.0 * s * lift, shx + px * 7.0 * s * lift, shy + py * 7.0 * s * lift, 2.0 * s, alpha(BLACK, 0.18));
    for dir in [-1.0, 1.0] {
        let wx = sx + px * dir * 7.0 * s * lift - fx * 2.0 * s;
        let wy = sy + py * dir * 7.0 * s * lift - fy * 2.0 * s;
        draw_line(sx, sy, wx, wy, 1.8 * s, ink);
    }
    draw_ellipse(sx, sy, 3.2 * s, 1.5 * s, heading, ink);
}

/// A cartoon tumble: the person flies, spins, then lies still before the
/// caller switches them to a dazed state.
pub struct Fling {
    pub vel: Vec2,
    pub spin: f32,
    pub rot: f32,
    pub t: f32,
    pub drag: f32,
    pub duration: f32,
}

impl Fling {
    pub fn new(dir: Vec2, speed: f32, spin: f32) -> Self {
        let d = if dir.length() < 0.01 { vec2(0.0, 1.0) } else { dir.normalize() };
        Fling { vel: d * speed, spin, rot: 0.0, t: 0.0, drag: 4.5, duration: 0.75 }
    }

    /// A longer, flatter flight: lower drag, more air time.
    pub fn launched(dir: Vec2, speed: f32, spin: f32) -> Self {
        let mut f = Fling::new(dir, speed, spin);
        f.drag = 2.6;
        f.duration = 1.2;
        f
    }

    /// Advances the tumble; returns true once it has come to rest.
    pub fn update(&mut self, pos: &mut Vec2, dt: f32) -> bool {
        *pos += self.vel * dt;
        self.vel *= 1.0 - (self.drag * dt).min(1.0);
        self.rot += self.spin * dt;
        self.spin *= 1.0 - (3.0 * dt).min(1.0);
        self.t += dt;
        self.t > self.duration
    }
}

/// Someone mid-tumble or sprawled on the ground.
pub fn draw_person_flung(sx: f32, sy: f32, rot: f32, shirt: Color, skin: Color, scale: f32) {
    let s = scale;
    draw_ellipse(sx + SHADOW_OFFSET.x * 0.3, sy + SHADOW_OFFSET.y * 0.3, 9.0 * s, 5.0 * s, rot, alpha(BLACK, 0.3));
    let (ry, rx) = rot.sin_cos();
    // Limbs splayed.
    for a in [0.7, -0.7, 2.4, -2.4] {
        let (ly, lx) = (rot + a).sin_cos();
        draw_line(sx, sy, sx + lx * 8.0 * s, sy + ly * 8.0 * s, 2.2 * s, skin);
    }
    draw_ellipse(sx, sy, 8.5 * s, 4.0 * s, rot, shirt);
    draw_circle(sx + rx * 8.0 * s, sy + ry * 8.0 * s, 3.4 * s, skin);
    draw_circle(sx + rx * 9.0 * s, sy + ry * 9.0 * s, 2.6 * s, Color::from_hex(0x1a1410));
}

/// Sitting up, seeing stars.
pub fn draw_person_dazed(sx: f32, sy: f32, t: f32, shirt: Color, skin: Color, scale: f32) {
    let s = scale;
    draw_ellipse(sx + SHADOW_OFFSET.x * 0.3, sy + SHADOW_OFFSET.y * 0.3, 6.0 * s, 5.0 * s, 0.0, alpha(BLACK, 0.3));
    draw_ellipse(sx, sy + 1.0, 6.0 * s, 4.5 * s, 0.0, shirt);
    draw_circle(sx, sy - 1.0, 3.6 * s, skin);
    draw_circle(sx, sy - 2.0, 2.8 * s, Color::from_hex(0x1a1410));
    for i in 0..3 {
        let a = t * 5.0 + i as f32 * 2.1;
        let (ay, ax) = a.sin_cos();
        let star = Color::from_hex(0xffe27a);
        let (px, py) = (sx + ax * 8.0 * s, sy - 3.0 + ay * 3.0 * s);
        draw_line(px - 2.0, py, px + 2.0, py, 1.2, star);
        draw_line(px, py - 2.0, px, py + 2.0, 1.2, star);
    }
}
