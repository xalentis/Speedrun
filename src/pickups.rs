//! Things worth driving over: weapon crates, prizes, repairs and nitro.

use crate::consts::*;
use crate::obstacles::circle_box;
use crate::rng::Rng;
use crate::sprites;
use crate::util::*;
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PickupKind {
    Flamethrower,
    Shield,
    Coin,
    Note,
    Spanner,
    Nitro,
}

impl PickupKind {
    pub fn label(self) -> &'static str {
        match self {
            PickupKind::Flamethrower => "FLAMETHROWER",
            PickupKind::Shield => "SHIELD",
            PickupKind::Coin => "+50",
            PickupKind::Note => "+200",
            PickupKind::Spanner => "REPAIRED",
            PickupKind::Nitro => "NITRO!",
        }
    }
}

pub struct Pickup {
    pub kind: PickupKind,
    pub pos: Vec2,
    pub phase: f32,
}

pub struct Pickups {
    pub items: Vec<Pickup>,
    crate_flame: RenderTarget,
    crate_shield: RenderTarget,
    next_y: f32,
    rng: Rng,
}

const CRATE: f32 = 30.0;

impl Pickups {
    pub fn new() -> Self {
        Pickups { items: Vec::new(), crate_flame: bake_crate(true), crate_shield: bake_crate(false), next_y: 900.0, rng: Rng::new(777) }
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.next_y = 900.0;
    }

    pub fn update(&mut self, car_y: f32, car_damage: f32, ahead: f32) {
        let finish_y = LEVEL_LENGTH_M * PX_PER_M;
        while self.next_y < ahead {
            let wy = self.next_y;
            if wy < finish_y - 150.0 {
                let first = self.items.is_empty() && wy < 1200.0;
                let kind = if first {
                    if self.rng.chance(0.5) { PickupKind::Flamethrower } else { PickupKind::Shield }
                } else {
                    let spanner_w = if car_damage > 0.35 { 22.0 } else { 10.0 };
                    let roll = self.rng.range(0.0, 34.0 + 12.0 + 16.0 + 16.0 + spanner_w + 6.0);
                    if roll < 34.0 {
                        PickupKind::Coin
                    } else if roll < 46.0 {
                        PickupKind::Note
                    } else if roll < 62.0 {
                        PickupKind::Flamethrower
                    } else if roll < 78.0 {
                        PickupKind::Shield
                    } else if roll < 78.0 + spanner_w {
                        PickupKind::Spanner
                    } else {
                        PickupKind::Nitro
                    }
                };
                let lane = self.rng.range_i(0, LANES as i32 - 1);
                let x = ROAD_X + LANE_W * (lane as f32 + 0.5) + self.rng.gauss() * 30.0;
                self.items.push(Pickup { kind, pos: vec2(x, wy), phase: self.rng.range(0.0, 6.28) });
                // Coins come in little runs.
                if kind == PickupKind::Coin {
                    for i in 1..self.rng.range_i(1, 4) {
                        self.items.push(Pickup { kind, pos: vec2(x, wy + i as f32 * 44.0), phase: self.rng.range(0.0, 6.28) });
                    }
                }
            }
            self.next_y += self.rng.range(520.0, 980.0);
        }
        self.items.retain(|p| p.pos.y > car_y - 300.0);
    }

    pub fn tick(&mut self, dt: f32) {
        for p in &mut self.items {
            p.phase += dt * 4.0;
        }
    }

    /// Pickups the car box has just driven over, removed from the road.
    pub fn collect(&mut self, centre: Vec2, hw: f32, hh: f32) -> Vec<Pickup> {
        let mut got = Vec::new();
        let mut i = 0;
        while i < self.items.len() {
            let p = &self.items[i];
            if (p.pos.y - centre.y).abs() < 160.0 && circle_box(p.pos, 15.0, centre, hw, hh) {
                got.push(self.items.swap_remove(i));
            } else {
                i += 1;
            }
        }
        got
    }

    pub fn draw(&self, to_screen: &dyn Fn(Vec2) -> Vec2, time: f32) {
        for p in &self.items {
            let s = to_screen(p.pos);
            if s.y < -40.0 || s.y > VH + 40.0 {
                continue;
            }
            // Pulsing ring so prizes read at speed.
            let pulse = 0.5 + 0.5 * (time * 4.0 + p.phase).sin();
            let ring_col = match p.kind {
                PickupKind::Coin | PickupKind::Note => Color::from_hex(0xffd84a),
                PickupKind::Spanner => Color::from_hex(0x7af0a8),
                PickupKind::Nitro => Color::from_hex(0x5ab8ff),
                _ => Color::from_hex(0xffffff),
            };
            draw_circle_lines(s.x, s.y, 16.0 + pulse * 5.0, 1.5, alpha(ring_col, 0.45 * (1.0 - pulse)));
            let bob = (time * 3.0 + p.phase).sin() * 2.0;
            match p.kind {
                PickupKind::Flamethrower | PickupKind::Shield => {
                    let rt = if p.kind == PickupKind::Flamethrower { &self.crate_flame } else { &self.crate_shield };
                    draw_texture_ex(&rt.texture, s.x - CRATE / 2.0 + SHADOW_OFFSET.x * 0.5, s.y - CRATE / 2.0 + SHADOW_OFFSET.y * 0.5, alpha(BLACK, 0.35), DrawTextureParams { dest_size: Some(vec2(CRATE, CRATE)), flip_y: RT_FLIP, ..Default::default() });
                    draw_texture_ex(&rt.texture, s.x - CRATE / 2.0, s.y - CRATE / 2.0 - bob, WHITE, DrawTextureParams { dest_size: Some(vec2(CRATE, CRATE)), flip_y: RT_FLIP, ..Default::default() });
                }
                PickupKind::Coin => {
                    let w = (p.phase.cos().abs() * 9.0).max(1.5);
                    draw_ellipse(s.x + 3.0, s.y + 4.0, w, 9.0, 0.0, alpha(BLACK, 0.3));
                    draw_ellipse(s.x, s.y - bob, w, 9.0, 0.0, Color::from_hex(0xc9931a));
                    draw_ellipse(s.x, s.y - bob, (w - 2.0).max(0.5), 7.0, 0.0, Color::from_hex(0xf6c842));
                    draw_ellipse(s.x - w * 0.3, s.y - bob - 3.0, (w * 0.3).max(0.3), 2.0, 0.0, alpha(WHITE, 0.6));
                }
                PickupKind::Note => {
                    let rot = (time * 2.0 + p.phase).sin() * 0.25;
                    draw_rectangle_ex(s.x + 3.0, s.y + 4.0, 24.0, 13.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: alpha(BLACK, 0.3) });
                    draw_rectangle_ex(s.x, s.y - bob, 24.0, 13.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: Color::from_hex(0x8fbf7a) });
                    draw_rectangle_ex(s.x, s.y - bob, 20.0, 9.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: Color::from_hex(0xb9dba4) });
                    draw_circle(s.x - 6.0 * rot.cos(), s.y - bob - 6.0 * rot.sin(), 2.8, Color::from_hex(0x5f8f4a));
                    draw_line(s.x + 2.0, s.y - bob - 2.0, s.x + 8.0, s.y - bob - 2.0, 1.2, Color::from_hex(0x3f6f30));
                    draw_line(s.x + 2.0, s.y - bob + 1.5, s.x + 8.0, s.y - bob + 1.5, 1.2, Color::from_hex(0x3f6f30));
                }
                PickupKind::Spanner => {
                    let rot = 0.8 + (time * 1.5 + p.phase).sin() * 0.1;
                    let (dy, dx) = rot.sin_cos();
                    let col = Color::from_hex(0xc8ccd2);
                    let dark = Color::from_hex(0x7a7f88);
                    for (ox, oy, c) in [(3.0, 4.0, alpha(BLACK, 0.3)), (0.0, -bob, col)] {
                        let (ax, ay) = (s.x + ox - dx * 9.0, s.y + oy - dy * 9.0);
                        let (bx, by) = (s.x + ox + dx * 9.0, s.y + oy + dy * 9.0);
                        draw_line(ax, ay, bx, by, 4.5, c);
                        draw_circle(ax, ay, 5.0, c);
                        draw_circle(bx, by, 5.0, c);
                        if c.a > 0.9 {
                            draw_circle(ax, ay, 2.2, dark);
                            draw_circle(bx, by, 2.2, dark);
                        }
                    }
                }
                PickupKind::Nitro => {
                    rrect(s.x - 7.0 + 3.0, s.y - 11.0 + 4.0, 14.0, 22.0, 4.0, alpha(BLACK, 0.3));
                    rrect(s.x - 7.0, s.y - 11.0 - bob, 14.0, 22.0, 4.0, Color::from_hex(0x1e4ea3));
                    rrect(s.x - 5.0, s.y - 9.0 - bob, 10.0, 18.0, 3.0, Color::from_hex(0x3a8fd9));
                    draw_rectangle(s.x - 3.0, s.y - 14.0 - bob, 6.0, 4.0, Color::from_hex(0x9aa0a8));
                    draw_line(s.x - 3.0, s.y + 3.0 - bob, s.x - 3.0, s.y - 5.0 - bob, 1.6, WHITE);
                    draw_line(s.x - 3.0, s.y - 5.0 - bob, s.x + 3.0, s.y + 3.0 - bob, 1.6, WHITE);
                    draw_line(s.x + 3.0, s.y + 3.0 - bob, s.x + 3.0, s.y - 5.0 - bob, 1.6, WHITE);
                }
            }
        }
    }
}

impl Pickups {
    /// Static picture of a crate for menus.
    pub fn draw_icon(&self, kind: PickupKind, s: Vec2, scale: f32) {
        let rt = if kind == PickupKind::Flamethrower { &self.crate_flame } else { &self.crate_shield };
        let sz = CRATE * scale;
        draw_texture_ex(&rt.texture, s.x - sz / 2.0 + 4.0, s.y - sz / 2.0 + 5.0, alpha(BLACK, 0.35), DrawTextureParams { dest_size: Some(vec2(sz, sz)), flip_y: RT_FLIP, ..Default::default() });
        draw_texture_ex(&rt.texture, s.x - sz / 2.0, s.y - sz / 2.0, WHITE, DrawTextureParams { dest_size: Some(vec2(sz, sz)), flip_y: RT_FLIP, ..Default::default() });
    }
}

/// A wooden crate with a flame or a shield bubble painted on the lid.
fn bake_crate(flame: bool) -> RenderTarget {
    sprites::bake(CRATE, CRATE, 3.0, move || {
        let wood = Color::from_hex(0xb07a3c);
        rrect(0.0, 0.0, CRATE, CRATE, 3.0, shade(wood, 0.6));
        rrect(1.5, 1.5, CRATE - 3.0, CRATE - 3.0, 2.5, wood);
        for i in 1..3 {
            let y = i as f32 * CRATE / 3.0;
            draw_line(2.0, y, CRATE - 2.0, y, 1.0, shade(wood, 0.7));
        }
        draw_line(2.0, 2.0, CRATE - 2.0, CRATE - 2.0, 1.5, shade(wood, 1.15));
        draw_line(CRATE - 2.0, 2.0, 2.0, CRATE - 2.0, 1.5, shade(wood, 1.15));
        rrect(5.0, 5.0, CRATE - 10.0, CRATE - 10.0, 2.0, Color::from_hex(0xf5f0e6));
        let c = CRATE / 2.0;
        if flame {
            fill_convex(&[vec2(c, 7.0), vec2(c + 6.0, 15.0), vec2(c + 4.0, 22.0), vec2(c, 24.0), vec2(c - 4.0, 22.0), vec2(c - 6.0, 15.0)], Color::from_hex(0xe8471f));
            fill_convex(&[vec2(c, 12.0), vec2(c + 3.0, 17.0), vec2(c, 22.0), vec2(c - 3.0, 17.0)], Color::from_hex(0xffc83a));
        } else {
            // A blue bubble with a small car inside it.
            draw_circle(c, c + 1.0, 9.5, Color::from_hex(0x7ad0ff));
            draw_circle(c, c + 1.0, 8.0, Color::from_hex(0xbfe8ff));
            rrect(c - 2.5, c - 4.0, 5.0, 10.0, 1.5, Color::from_hex(0xe8471f));
            draw_circle(c - 3.5, c - 2.0, 2.2, alpha(WHITE, 0.8));
        }
    })
}
