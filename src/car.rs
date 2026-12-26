//! The player's car: arcade physics and a procedurally baked top-down sprite.

use crate::consts::*;
use crate::util::*;
use macroquad::prelude::*;

/// Native sprite size; it is drawn scaled by `CAR_SCALE`.
pub const CAR_W: f32 = 72.0;
pub const CAR_H: f32 = 132.0;
pub const CAR_SCALE: f32 = 1.12;
pub const CAR_DW: f32 = CAR_W * CAR_SCALE;
pub const CAR_DH: f32 = CAR_H * CAR_SCALE;

#[derive(Default, Clone, Copy)]
pub struct Input {
    pub throttle: bool,
    pub brake: bool,
    /// -1 (left) .. 1 (right)
    pub steer: f32,
}

pub struct Car {
    /// Lateral position in virtual pixels (centre of the car).
    pub x: f32,
    /// Forward position in world pixels.
    pub y: f32,
    /// km/h
    pub speed: f32,
    /// px/s sideways
    pub lat_vel: f32,
    /// radians, visual body yaw
    pub tilt: f32,
    /// 0..1
    pub damage: f32,
    pub off_road: bool,
    /// Set for one tick when the car hits the outer wall; magnitude = impact.
    pub wall_hit: f32,
    /// Set for one tick when a wheel mounts the kerb at speed; magnitude 0..1.
    pub kerb_bump: f32,
    pub wrecked: bool,
    /// Seconds of nitro left.
    pub boost: f32,
    /// Seconds of reduced grip left (burst water pipes).
    pub slippery: f32,
    /// Seconds the car itself burns after a barricade.
    pub on_fire: f32,
    pub sprite: RenderTarget,
    /// Progressive damage overlays: dents, cracked glass, scorched bonnet.
    overlays: [RenderTarget; 3],
}

impl Car {
    pub fn new() -> Self {
        Car {
            x: ROAD_X + LANE_W * 1.5,
            y: 0.0,
            speed: 0.0,
            lat_vel: 0.0,
            tilt: 0.0,
            damage: 0.0,
            off_road: false,
            wall_hit: 0.0,
            kerb_bump: 0.0,
            wrecked: false,
            boost: 0.0,
            slippery: 0.0,
            on_fire: 0.0,
            sprite: bake_car_sprite(),
            overlays: bake_damage_overlays(),
        }
    }

    /// Collision box used against obstacles: centre and half extents (x lateral, y world-forward).
    pub fn hitbox(&self) -> (Vec2, f32, f32) {
        (vec2(self.x, self.y), CAR_DW * 0.42, CAR_DH * 0.46)
    }

    /// How much a hit hurts at the current speed.
    pub fn impact_factor(&self) -> f32 {
        (self.speed / 90.0).clamp(0.25, 1.3)
    }

    pub fn apply_damage(&mut self, amount: f32) {
        self.damage = (self.damage + amount).min(1.0);
        if self.damage >= 1.0 {
            self.wrecked = true;
        }
    }

    pub fn reset(&mut self) {
        self.x = ROAD_X + LANE_W * 1.5;
        self.y = 0.0;
        self.speed = 0.0;
        self.lat_vel = 0.0;
        self.tilt = 0.0;
        self.damage = 0.0;
        self.off_road = false;
        self.wall_hit = 0.0;
        self.kerb_bump = 0.0;
        self.wrecked = false;
        self.boost = 0.0;
        self.slippery = 0.0;
        self.on_fire = 0.0;
    }

    pub fn top_speed(&self) -> f32 {
        if self.boost > 0.0 {
            NITRO_SPEED
        } else {
            MAX_SPEED
        }
    }

    pub fn update(&mut self, input: &Input, dt: f32) {
        self.wall_hit = 0.0;
        self.kerb_bump = 0.0;
        let v = self.speed;
        let input = if self.wrecked { Input { throttle: false, brake: true, steer: 0.0 } } else { *input };
        let input = &input;

        // Longitudinal.
        self.boost = (self.boost - dt).max(0.0);
        let vmax = self.top_speed();
        if input.throttle {
            let mut accel = (36.0 * (1.0 - (v / vmax).powf(1.6))).max(3.0);
            if self.boost > 0.0 {
                accel = accel.max(60.0);
            }
            self.speed += accel * dt;
        } else if input.brake {
            self.speed -= 80.0 * dt;
        } else {
            self.speed -= (5.0 + v * 0.03) * dt;
        }
        if self.off_road {
            // Pavement costs speed: it bleeds toward 70 km/h.
            let excess = (self.speed - 70.0).max(0.0);
            self.speed -= excess * 1.2 * dt;
        }
        let surface = crate::surface::at(self.y);
        if surface == crate::surface::Surface::Flood {
            let excess = (self.speed - 75.0).max(0.0);
            self.speed -= excess * 1.6 * dt;
        }
        self.speed = self.speed.max(0.0);
        if self.boost > 0.0 {
            self.speed = self.speed.min(NITRO_SPEED);
        } else if self.speed > MAX_SPEED {
            // Ease back down when nitro runs out rather than snapping.
            self.speed = approach(self.speed, MAX_SPEED, 40.0 * dt);
        }

        // Lateral. You cannot steer a stationary car, and a fast car gets twitchy
        // so authority is slightly reduced at the top end.
        self.slippery = (self.slippery - dt).max(0.0);
        self.on_fire = (self.on_fire - dt).max(0.0);
        let mut authority = (v / 40.0).clamp(0.0, 1.0) * (1.0 - 0.3 * v / MAX_SPEED);
        let (mut rate_on, mut rate_off): (f32, f32) = (2600.0, 3600.0);
        if self.slippery > 0.0 {
            // Wet tarmac: less bite, and the car keeps sliding once it moves.
            authority *= 0.55;
            rate_on = 900.0;
            rate_off = 500.0;
        }
        match surface {
            crate::surface::Surface::Dirt => {
                authority *= 0.85;
                rate_on = rate_on.min(1800.0);
                rate_off = rate_off.min(1400.0);
            }
            crate::surface::Surface::Flood => {
                authority *= 0.65;
                rate_on = rate_on.min(1100.0);
                rate_off = rate_off.min(600.0);
            }
            _ => {}
        }
        let target = input.steer * 560.0 * authority;
        let rate = if input.steer.abs() > 0.1 { rate_on } else { rate_off };
        self.lat_vel = approach(self.lat_vel, target, rate * dt);
        self.x += self.lat_vel * dt;

        let min_x = LEFT_LIMIT + CAR_DW * 0.5 + 4.0;
        let max_x = RIGHT_LIMIT - CAR_DW * 0.5 - 4.0;
        if self.x < min_x {
            self.x = min_x;
            if self.lat_vel < -60.0 {
                self.wall_hit = -self.lat_vel / 560.0;
                self.damage = (self.damage + 0.02 * self.wall_hit).min(1.0);
            }
            self.lat_vel = -self.lat_vel * 0.25;
        } else if self.x > max_x {
            self.x = max_x;
            if self.lat_vel > 60.0 {
                self.wall_hit = self.lat_vel / 560.0;
                self.damage = (self.damage + 0.02 * self.wall_hit).min(1.0);
            }
            self.lat_vel = -self.lat_vel * 0.25;
        }

        let half = CAR_DW * 0.38;
        let was_off = self.off_road;
        self.off_road = self.x - half < ROAD_X || self.x + half > ROAD_X + ROAD_W;
        if self.off_road && !was_off && self.speed > 30.0 {
            self.kerb_bump = (self.speed / MAX_SPEED).clamp(0.2, 1.0);
        }

        let tilt_target = (self.lat_vel / 560.0) * 0.22;
        self.tilt = approach(self.tilt, tilt_target, 1.6 * dt);

        // On a bend the car wants to carry straight on: it drifts toward the
        // outside unless steered. Half strength, so bends are a task, not a wall.
        let forward = self.speed * PX_PER_KMH;
        self.x -= crate::curve::slope(self.y) * forward * dt * 0.5;
        self.y += forward * dt;
    }

    pub fn distance_m(&self) -> f32 {
        self.y / PX_PER_M
    }

    /// Rear wheel positions in world space (x screen-lateral, y world-forward).
    pub fn rear_wheels(&self) -> [Vec2; 2] {
        let (s, c) = self.tilt.sin_cos();
        let local = [vec2(-24.0 * CAR_SCALE, -40.0 * CAR_SCALE), vec2(24.0 * CAR_SCALE, -40.0 * CAR_SCALE)];
        let mut out = [Vec2::ZERO; 2];
        for (i, l) in local.iter().enumerate() {
            // local y is forward (+), rotate by tilt (positive tilt = nose right).
            let rx = l.x * c + l.y * s;
            let ry = -l.x * s + l.y * c;
            out[i] = vec2(self.x + rx, self.y + ry);
        }
        out
    }

    pub fn draw(&self, sx: f32, sy: f32, road_angle: f32) {
        let params = |rot: f32| DrawTextureParams {
            dest_size: Some(vec2(CAR_DW, CAR_DH)),
            rotation: rot,
            flip_y: RT_FLIP,
            ..Default::default()
        };
        // Shaped shadow: the sprite itself, tinted black, offset toward the sun's far side.
        draw_texture_ex(
            &self.sprite.texture,
            sx - CAR_DW / 2.0 + SHADOW_OFFSET.x,
            sy - CAR_DH / 2.0 + SHADOW_OFFSET.y,
            Color::new(0.0, 0.0, 0.0, SHADOW_ALPHA),
            params(self.tilt + road_angle),
        );
        draw_texture_ex(&self.sprite.texture, sx - CAR_DW / 2.0, sy - CAR_DH / 2.0, WHITE, params(self.tilt + road_angle));
        let stages = [(0.15, 0.35), (0.45, 0.3), (0.72, 0.28)];
        for (i, (start, span)) in stages.iter().enumerate() {
            let a = ((self.damage - start) / span).clamp(0.0, 1.0);
            if a > 0.0 {
                draw_texture_ex(&self.overlays[i].texture, sx - CAR_DW / 2.0, sy - CAR_DH / 2.0, alpha(WHITE, a), params(self.tilt + road_angle));
            }
        }
    }
}

fn bake_damage_overlays() -> [RenderTarget; 3] {
    let dents = crate::sprites::bake(CAR_W, CAR_H, 3.0, || {
        let mut r = crate::rng::Rng::new(77);
        for _ in 0..7 {
            let (x, y) = (r.range(12.0, 60.0), r.range(10.0, 122.0));
            soft_ellipse(x, y, r.range(4.0, 8.0), r.range(3.0, 6.0), Color::new(0.1, 0.08, 0.06, 0.55), 3);
            draw_line(x - 3.0, y, x + 4.0, y + 1.5, 1.2, Color::new(0.75, 0.75, 0.78, 0.6));
        }
        // Scraped paint along both flanks.
        for x in [9.0, 61.0] {
            for _ in 0..5 {
                let y = r.range(20.0, 115.0);
                draw_line(x, y, x + 2.0, y + r.range(6.0, 16.0), 1.5, Color::new(0.8, 0.8, 0.82, 0.5));
            }
        }
    });
    let cracks = crate::sprites::bake(CAR_W, CAR_H, 3.0, || {
        let mut r = crate::rng::Rng::new(78);
        let (cx, cy) = (r.range(22.0, 50.0), r.range(44.0, 54.0));
        for i in 0..9 {
            let a = i as f32 / 9.0 * std::f32::consts::TAU + r.gauss() * 0.3;
            let len = r.range(6.0, 16.0);
            draw_line(cx, cy, cx + a.cos() * len, cy + a.sin() * len * 0.6, 1.0, Color::new(1.0, 1.0, 1.0, 0.75));
        }
        draw_circle_lines(cx, cy, 4.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.6));
        // A hanging bumper and a lost headlight.
        draw_rectangle(10.0, 118.0, 20.0, 6.0, Color::new(0.1, 0.1, 0.12, 0.8));
        draw_rectangle(48.0, 8.0, 12.0, 6.0, Color::new(0.15, 0.15, 0.17, 0.9));
    });
    let scorch = crate::sprites::bake(CAR_W, CAR_H, 3.0, || {
        soft_ellipse(36.0, 26.0, 22.0, 16.0, Color::new(0.05, 0.04, 0.03, 0.8), 4);
        soft_ellipse(30.0, 32.0, 10.0, 8.0, Color::new(0.0, 0.0, 0.0, 0.7), 3);
        draw_rectangle(9.0, 7.0, 54.0, 118.0, Color::new(0.1, 0.08, 0.06, 0.25));
    });
    [dents, cracks, scorch]
}

/// Draw the hatchback at native size (72x132, nose at the top) and bake it at 3x.
fn bake_car_sprite() -> RenderTarget {
    crate::sprites::bake(CAR_W, CAR_H, 3.0, || {
        let body = Color::from_hex(0xf0a132);
        let body_dark = shade(body, 0.72);
        let body_light = shade(body, 1.12);
        let glass = Color::from_hex(0x27394b);
        let glass_light = Color::from_hex(0x4d6b84);
        let rubber = Color::from_hex(0x1b1b1e);
        let hub = Color::from_hex(0x6d6d72);
        let trim = Color::from_hex(0x2e2e33);
        let stripe = Color::from_hex(0xf4efe2);

        // Wheels sit under the body and poke out a few pixels each side.
        for (wx, wy) in [(3.0, 20.0), (57.0, 20.0), (3.0, 92.0), (57.0, 92.0)] {
            rrect(wx, wy, 12.0, 24.0, 3.0, rubber);
            rrect(wx + 3.0, wy + 6.0, 6.0, 12.0, 2.0, hub);
        }

        // Body shell with a bevelled edge: dark rim, main colour, light centre.
        rrect(7.0, 5.0, 58.0, 122.0, 11.0, body_dark);
        rrect(9.0, 7.0, 54.0, 118.0, 10.0, body);
        rrect(13.0, 11.0, 46.0, 110.0, 8.0, body_light);
        rrect(9.0, 7.0, 54.0, 118.0, 10.0, alpha(body, 0.55));

        // Bumpers.
        rrect(10.0, 5.0, 52.0, 7.0, 3.0, trim);
        rrect(10.0, 120.0, 52.0, 7.0, 3.0, trim);
        // Grille.
        rrect(27.0, 12.0, 18.0, 4.0, 1.5, trim);

        // Headlights and tail lights.
        for lx in [12.0, 48.0] {
            rrect(lx, 8.0, 12.0, 6.0, 2.0, Color::from_hex(0xfff2b0));
            rrect(lx + 2.0, 9.0, 8.0, 3.0, 1.0, Color::from_hex(0xffffff));
            rrect(lx, 118.0, 12.0, 5.0, 2.0, Color::from_hex(0xc0241e));
            rrect(lx + 1.0, 119.0, 5.0, 3.0, 1.0, Color::from_hex(0xff5a4a));
        }

        // Racing stripes down the centre line.
        draw_rectangle(31.0, 16.0, 3.5, 104.0, stripe);
        draw_rectangle(37.5, 16.0, 3.5, 104.0, stripe);

        // Bonnet creases.
        draw_line(17.0, 20.0, 17.0, 38.0, 1.5, alpha(body_dark, 0.7));
        draw_line(55.0, 20.0, 55.0, 38.0, 1.5, alpha(body_dark, 0.7));

        // Windscreen (trapezoid), rear window and roof pillars.
        quad([vec2(15.0, 40.0), vec2(57.0, 40.0), vec2(60.0, 58.0), vec2(12.0, 58.0)], glass);
        quad([vec2(18.0, 43.0), vec2(30.0, 43.0), vec2(22.0, 55.0), vec2(14.5, 55.0)], alpha(glass_light, 0.75));
        draw_line(40.0, 42.0, 50.0, 56.0, 1.2, alpha(WHITE, 0.25));
        rrect(12.0, 58.0, 48.0, 36.0, 3.0, body);
        rrect(14.0, 60.0, 44.0, 32.0, 3.0, body_light);
        draw_line(12.0, 58.0, 12.0, 94.0, 2.0, trim);
        draw_line(60.0, 58.0, 60.0, 94.0, 2.0, trim);
        // Roof stripe continuation.
        draw_rectangle(31.0, 58.0, 3.5, 36.0, stripe);
        draw_rectangle(37.5, 58.0, 3.5, 36.0, stripe);
        quad([vec2(12.0, 94.0), vec2(60.0, 94.0), vec2(57.0, 108.0), vec2(15.0, 108.0)], glass);
        quad([vec2(14.0, 96.0), vec2(26.0, 96.0), vec2(24.0, 105.0), vec2(16.5, 105.0)], alpha(glass_light, 0.6));

        // Mirrors.
        rrect(1.0, 50.0, 8.0, 5.0, 2.0, trim);
        rrect(63.0, 50.0, 8.0, 5.0, 2.0, trim);
        draw_rectangle(2.0, 51.0, 5.0, 3.0, body);
        draw_rectangle(65.0, 51.0, 5.0, 3.0, body);

        // Antenna.
        draw_line(56.0, 100.0, 60.0, 114.0, 1.0, trim);

        // Road grime around the arches and the rear.
        let grime = Color::new(0.30, 0.22, 0.14, 0.35);
        soft_ellipse(13.0, 34.0, 6.0, 9.0, grime, 3);
        soft_ellipse(59.0, 34.0, 6.0, 9.0, grime, 3);
        soft_ellipse(16.0, 112.0, 9.0, 6.0, grime, 3);
        soft_ellipse(54.0, 114.0, 8.0, 5.0, grime, 3);
    })
}
