//! Live street life: pedestrians, dogs, stall smoke and crows. Spawned from
//! chunk plans as chunks come into view, dropped again when they fall behind.

use crate::actors::*;
use crate::obstacles::circle_box;
use crate::particles::{Particle, Particles};
use crate::rng::Rng;
use crate::road::Road;
use macroquad::prelude::*;
use std::collections::HashSet;

pub struct Walker {
    pos: Vec2,
    dir: f32,
    speed: f32,
    shirt: Color,
    skin: Color,
    scale: f32,
    phase: f32,
    chunk: i64,
    pause: f32,
    fling: Option<Fling>,
    dazed: f32,
}

pub struct Dog {
    pos: Vec2,
    dir: f32,
    speed: f32,
    coat: Color,
    phase: f32,
    chunk: i64,
}

pub struct Crow {
    pos: Vec2,
    vel: Vec2,
    phase: f32,
    scale: f32,
}

pub struct Ambient {
    walkers: Vec<Walker>,
    dogs: Vec<Dog>,
    crows: Vec<Crow>,
    spawned: HashSet<i64>,
    crow_timer: f32,
    rng: Rng,
}

impl Ambient {
    pub fn new() -> Self {
        Ambient { walkers: Vec::new(), dogs: Vec::new(), crows: Vec::new(), spawned: HashSet::new(), crow_timer: 4.0, rng: Rng::new(99) }
    }

    pub fn clear(&mut self) {
        self.walkers.clear();
        self.dogs.clear();
        self.crows.clear();
        self.spawned.clear();
    }

    /// Spawn life for chunks entering `lo..=hi`, retire it for chunks well outside.
    pub fn sync(&mut self, lo: i64, hi: i64, road: &Road) {
        for idx in lo..=hi {
            if self.spawned.contains(&idx) {
                continue;
            }
            let Some(plan) = road.plan_of(idx) else { continue };
            for w in &plan.walkers {
                self.walkers.push(Walker { pos: vec2(w.x, w.wy), dir: w.dir, speed: w.speed, shirt: w.shirt, skin: w.skin, scale: w.scale, phase: w.phase, chunk: idx, pause: 0.0, fling: None, dazed: 0.0 });
            }
            for d in &plan.dogs {
                self.dogs.push(Dog { pos: vec2(d.x, d.wy), dir: d.dir, speed: 55.0, coat: d.coat, phase: 0.0, chunk: idx });
            }
            self.spawned.insert(idx);
        }
        let keep = |c: i64| c >= lo - 1 && c <= hi + 1;
        self.walkers.retain(|w| keep(w.chunk));
        self.dogs.retain(|d| keep(d.chunk));
        self.spawned.retain(|c| keep(*c));
    }

    pub fn update(&mut self, dt: f32, car_y: f32, car_sy: f32, lo: i64, hi: i64, road: &Road, particles: &mut Particles) {
        for w in &mut self.walkers {
            if let Some(f) = &mut w.fling {
                if f.update(&mut w.pos, dt) {
                    w.fling = None;
                    w.dazed = 3.0;
                }
                // Nobody goes through a building.
                w.pos.x = w.pos.x.clamp(crate::consts::LEFT_LIMIT + 8.0, crate::consts::RIGHT_LIMIT - 8.0);
                continue;
            }
            if w.dazed > 0.0 {
                w.dazed -= dt;
                continue;
            }
            if w.speed > 0.0 {
                if w.pause > 0.0 {
                    w.pause -= dt;
                } else {
                    w.pos.y += w.dir * w.speed * dt;
                    w.phase += w.speed * dt * 0.22;
                    if self.rng.chance(0.002) {
                        w.pause = self.rng.range(0.5, 2.5);
                    }
                    if self.rng.chance(0.0008) {
                        w.dir = -w.dir;
                    }
                }
            } else {
                w.phase += dt * 1.5;
            }
        }
        for d in &mut self.dogs {
            d.pos.y += d.dir * d.speed * dt;
            d.phase += dt * 6.0;
            if self.rng.chance(0.003) {
                d.dir = -d.dir;
            }
        }

        // Smoke from chai boilers and tandoors that are on screen.
        for idx in lo..=hi {
            let Some(plan) = road.plan_of(idx) else { continue };
            for e in &plan.emitters {
                let sy = car_sy - (e.y - car_y);
                if sy < -40.0 || sy > crate::consts::VH + 40.0 {
                    continue;
                }
                if self.rng.chance(0.12) {
                    particles.spawn(Particle {
                        pos: *e + vec2(self.rng.gauss() * 2.0, self.rng.gauss() * 2.0),
                        vel: vec2(18.0 + self.rng.gauss() * 10.0, 14.0 + self.rng.gauss() * 10.0),
                        life: 2.2,
                        max_life: 2.2,
                        size0: 3.0,
                        size1: 16.0,
                        c0: Color::new(0.85, 0.82, 0.78, 0.45),
                        c1: Color::new(0.8, 0.8, 0.8, 0.0),
                        drag: 0.4,
                    additive: false,
                    });
                }
            }
        }

        // Sun glinting on river water.
        for idx in lo..=hi {
            let Some(plan) = road.plan_of(idx) else { continue };
            if let Some(f) = &plan.feature {
                if let crate::scenery::Feature::River { w } = f.kind {
                    let sy = car_sy - (f.wy - car_y);
                    if sy < -w || sy > crate::consts::VH + w {
                        continue;
                    }
                    for _ in 0..2 {
                        if self.rng.chance(0.5) {
                            let x = self.rng.range(-200.0, crate::consts::VW + 200.0);
                            if x > crate::consts::LEFT_LIMIT - 20.0 && x < crate::consts::RIGHT_LIMIT + 20.0 {
                                continue;
                            }
                            particles.spawn(Particle {
                                pos: vec2(x, f.wy + self.rng.range(-w / 2.0 + 12.0, w / 2.0 - 12.0)),
                                vel: vec2(self.rng.range(10.0, 30.0), 0.0),
                                life: self.rng.range(0.3, 0.7),
                                max_life: 0.7,
                                size0: 1.0,
                                size1: 5.0,
                                c0: Color::new(1.0, 1.0, 0.95, 0.9),
                                c1: Color::new(1.0, 1.0, 0.95, 0.0),
                                drag: 0.0,
                                additive: true,
                            });
                        }
                    }
                }
            }
        }

        // Crows: a flock crosses the road every so often.
        self.crow_timer -= dt;
        if self.crow_timer <= 0.0 {
            self.crow_timer = self.rng.range(5.0, 11.0);
            let from_left = self.rng.chance(0.5);
            let n = self.rng.range_i(4, 9);
            let base_y = car_y + self.rng.range(-150.0, 450.0);
            let vx = if from_left { 1.0 } else { -1.0 } * self.rng.range(95.0, 140.0);
            for i in 0..n {
                let x = if from_left { -60.0 } else { crate::consts::VW + 60.0 } - vx.signum() * i as f32 * 22.0;
                self.crows.push(Crow {
                    pos: vec2(x + self.rng.gauss() * 8.0, base_y + i as f32 * 14.0 * if i % 2 == 0 { 1.0 } else { -1.0 } + self.rng.gauss() * 10.0),
                    vel: vec2(vx, self.rng.gauss() * 12.0),
                    phase: self.rng.range(0.0, 6.0),
                    scale: self.rng.range(0.8, 1.15),
                });
            }
        }
        for c in &mut self.crows {
            c.pos += c.vel * dt;
            c.phase += dt * 18.0;
        }
        self.crows.retain(|c| c.pos.x > -200.0 && c.pos.x < crate::consts::VW + 200.0 && (c.pos.y - car_y).abs() < 2000.0);
    }

    /// Pavement walkers the car box has just run into; they tumble. Returns their positions.
    pub fn collide(&mut self, centre: Vec2, hw: f32, hh: f32, car_speed: f32, shield: bool) -> Vec<Vec2> {
        let mut hits = Vec::new();
        for w in &mut self.walkers {
            if w.fling.is_some() || w.dazed > 0.0 {
                continue;
            }
            if (w.pos.y - centre.y).abs() > 120.0 {
                continue;
            }
            if circle_box(w.pos, 6.0 * w.scale, centre, hw, hh) {
                if shield {
                    let out = if w.pos.x > crate::consts::VW / 2.0 { 1.0 } else { -1.0 };
                    w.fling = Some(Fling::launched(vec2(out * 4.0, 1.0), 900.0 + car_speed * 2.0, self.rng.range(-18.0, 18.0)));
                } else {
                    let dir = vec2((w.pos.x - centre.x) * 1.5, (w.pos.y - centre.y).abs() + 40.0);
                    w.fling = Some(Fling::new(dir, 240.0 + car_speed * 2.5, self.rng.range(-12.0, 12.0)));
                }
                hits.push(w.pos);
            }
        }
        hits
    }

    /// Things that live on the ground: drawn before the car.
    pub fn draw_ground(&self, to_screen: &dyn Fn(Vec2) -> Vec2) {
        for w in &self.walkers {
            let s = to_screen(w.pos);
            if s.y < -20.0 || s.y > crate::consts::VH + 20.0 {
                continue;
            }
            if let Some(f) = &w.fling {
                draw_person_flung(s.x, s.y, f.rot, w.shirt, w.skin, w.scale);
                continue;
            }
            if w.dazed > 0.0 {
                draw_person_dazed(s.x, s.y, w.dazed * 1.7, w.shirt, w.skin, w.scale);
                continue;
            }
            let heading = if w.dir > 0.0 { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 } + crate::curve::angle(w.pos.y);
            let phase = if w.pause > 0.0 || w.speed == 0.0 { 0.3 } else { w.phase };
            draw_person(s.x, s.y, heading, phase, w.shirt, w.skin, w.scale);
        }
        for d in &self.dogs {
            let s = to_screen(d.pos);
            if s.y < -20.0 || s.y > crate::consts::VH + 20.0 {
                continue;
            }
            let heading = if d.dir > 0.0 { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 } + crate::curve::angle(d.pos.y);
            draw_dog(s.x, s.y, heading, d.phase, d.coat);
        }
    }

    /// Things in the air: drawn above everything but the HUD.
    pub fn draw_air(&self, to_screen: &dyn Fn(Vec2) -> Vec2) {
        for c in &self.crows {
            let s = to_screen(c.pos);
            let heading = c.vel.y.atan2(c.vel.x);
            draw_crow(s.x, s.y, heading, c.phase, c.scale);
        }
    }

    #[allow(dead_code)]
    pub fn counts(&self) -> (usize, usize) {
        (self.walkers.len(), self.crows.len())
    }
}
