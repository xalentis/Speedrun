//! Game state machine, fixed-step simulation and scene composition.

use crate::ambient::Ambient;
use crate::audio::{Audio, Sfx};
use crate::post::Post;
use crate::car::{Car, Input};
use crate::consts::*;
use crate::hud::{Hud, HudData, WeaponView};
use crate::levels::{self, LevelDef, Status};
use crate::obstacles::{self, HitEvent, Kind, Obstacles, WeaponFx};
use crate::pickups::{PickupKind, Pickups};
use crate::scenery::{self, Solidity};
use crate::particles::{Particle, Particles};
use crate::rng::Rng;
use crate::road::Road;
use crate::theme::Theme;
use crate::util::*;
use macroquad::prelude::*;

/// Stage cards on the title screen are laid out this many to a row.
const CARDS_PER_ROW: usize = 3;

#[derive(PartialEq, Clone, Copy)]
pub enum State {
    Title,
    Playing,
    Paused,
    Finished,
    Wrecked,
}

pub enum Weapon {
    Flamethrower { fuel: f32 },
    /// A bubble around the car that bumps everything aside; runs out on its own.
    Shield { time: f32 },
}

const FLAME_FUEL: f32 = 6.0;
const FLAME_REACH: f32 = 270.0;
const SHIELD_TIME: f32 = 5.0;

struct FloatText {
    text: String,
    pos: Vec2,
    life: f32,
    color: Color,
}

pub struct Game {
    pub theme: Theme,
    pub car: Car,
    pub road: Road,
    pub particles: Particles,
    pub ambient: Ambient,
    pub obstacles: Obstacles,
    pub pickups: Pickups,
    pub weapon: Option<Weapon>,
    fire_pressed: bool,
    junction_cache: std::collections::HashMap<i64, Option<(scenery::Feature, f32)>>,
    pub audio: Audio,
    post: Option<Post>,
    flame_on: bool,
    /// Set for a screenshot frame: the post shader drops shimmer and grain.
    pub still: bool,
    pub levels: Vec<LevelDef>,
    pub level: usize,
    /// Highlighted entry on the title screen.
    select: usize,
    pub hud: Hud,
    pub hits: i32,
    floats: Vec<FloatText>,
    flash: f32,
    hard_cd: f32,
    wreck_timer: f32,
    pub state: State,
    pub elapsed: f32,
    pub score: i64,
    pub auto: bool,
    time: f32,
    shake: f32,
    shake_off: Vec2,
    car_sy: f32,
    scene: RenderTarget,
    rng: Rng,
}

impl Game {
    pub async fn new(auto: bool, start_m: f32, level: usize) -> Game {
        let font = load_ttf_font_from_bytes(include_bytes!("../assets/fonts/Ubuntu-B.ttf")).expect("font");
        let font_c = load_ttf_font_from_bytes(include_bytes!("../assets/fonts/Ubuntu-C.ttf")).expect("font");
        let scene = render_target(VW as u32, VH as u32);
        scene.texture.set_filter(FilterMode::Linear);
        let mut car = Car::new();
        car.y = start_m * PX_PER_M;
        let levels = levels::all();
        let level = level.min(levels.len() - 1);
        let theme = (levels[level].theme)();
        crate::curve::set(theme.curve_seed, theme.curve_amp);
        crate::surface::set(theme.surfaces, theme.curve_seed);
        let obstacles = Obstacles::new(&theme);
        let audio = Audio::load().await;
        let post = if std::env::var("SPEEDRUN_NOPOST").is_ok() { None } else { Post::new() };
        Game {
            theme,
            car,
            road: Road::new(font.clone()),
            particles: Particles::new(),
            ambient: Ambient::new(),
            obstacles,
            pickups: Pickups::new(),
            weapon: None,
            fire_pressed: false,
            junction_cache: std::collections::HashMap::new(),
            audio,
            post,
            still: false,
            flame_on: false,
            levels,
            level,
            select: level,
            hud: Hud { font, font_c },
            state: if auto { State::Playing } else { State::Title },
            elapsed: 0.0,
            score: 0,
            auto,
            time: 0.0,
            shake: 0.0,
            shake_off: Vec2::ZERO,
            car_sy: VH * 0.66,
            scene,
            rng: Rng::new(42),
            hits: 0,
            floats: Vec::new(),
            flash: 0.0,
            hard_cd: 0.0,
            wreck_timer: 0.0,
        }
    }

    /// Switch everything theme-bound to another level and go back to the start line.
    pub fn set_level(&mut self, idx: usize) {
        self.level = idx;
        self.select = idx;
        self.theme = (self.levels[idx].theme)();
        crate::curve::set(self.theme.curve_seed, self.theme.curve_amp);
        crate::surface::set(self.theme.surfaces, self.theme.curve_seed);
        self.obstacles = Obstacles::new(&self.theme);
        self.road.reset();
        self.ambient.clear();
        self.particles.clear();
        self.pickups.clear();
        self.weapon = None;
        self.car.reset();
        self.car_sy = VH * 0.66;
    }

    fn restart(&mut self) {
        self.car.reset();
        self.particles.clear();
        self.ambient.clear();
        self.obstacles.clear();
        self.pickups.clear();
        self.weapon = None;
        self.floats.clear();
        self.hits = 0;
        self.flash = 0.0;
        self.wreck_timer = 0.0;
        self.elapsed = 0.0;
        self.audio.play(Sfx::Start, 0.7);
        self.score = 0;
        self.shake = 0.0;
        self.state = State::Playing;
    }

    /// Per-frame key handling for state changes.
    pub fn handle_keys(&mut self) {
        if is_key_pressed(KeyCode::M) {
            self.audio.toggle_mute();
        }
        match self.state {
            State::Title => {
                let n = self.levels.len();
                if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A) {
                    self.select = (self.select + n - 1) % n;
                }
                if is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D) {
                    self.select = (self.select + 1) % n;
                }
                if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
                    let below = self.select + CARDS_PER_ROW;
                    self.select = if below < n { below } else { self.select % CARDS_PER_ROW };
                }
                if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
                    self.select = if self.select >= CARDS_PER_ROW {
                        self.select - CARDS_PER_ROW
                    } else {
                        let last_row = (n - 1) / CARDS_PER_ROW * CARDS_PER_ROW;
                        (last_row + self.select).min(n - 1)
                    };
                }
                if self.levels[self.select].status == Status::Playable && self.select != self.level {
                    self.set_level(self.select);
                }
                if (is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space)) && self.levels[self.select].status == Status::Playable {
                    self.restart();
                }
            }
            State::Playing => {
                if is_key_pressed(KeyCode::P) {
                    self.state = State::Paused;
                }
                if is_key_pressed(KeyCode::Escape) {
                    self.set_level(self.level);
                    self.state = State::Title;
                }
                if is_key_pressed(KeyCode::Space) {
                    self.fire_pressed = true;
                }
            }
            State::Paused => {
                if is_key_pressed(KeyCode::P) || is_key_pressed(KeyCode::Enter) {
                    self.state = State::Playing;
                }
                if is_key_pressed(KeyCode::Escape) {
                    self.set_level(self.level);
                    self.state = State::Title;
                }
            }
            State::Finished => {
                if is_key_pressed(KeyCode::Enter) {
                    let next = self.level + 1;
                    if next < self.levels.len() && self.levels[next].status == Status::Playable {
                        self.set_level(next);
                    }
                    self.restart();
                }
                if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Backspace) {
                    self.set_level(self.level);
                    self.state = State::Title;
                }
            }
            State::Wrecked => {
                if is_key_pressed(KeyCode::Enter) {
                    self.restart();
                }
                if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Backspace) {
                    self.set_level(self.level);
                    self.state = State::Title;
                }
            }
        }
    }

    /// Common feedback for every collision: shake, flash, a label, score.
    fn register_hit(&mut self, label: &str, score: i64, world_pos: Vec2, shake: f32) {
        let sfx = match label {
            "COW!" | "TUK TUK!" | "TREE!" | "POLE!" | "BOLLARD!" | "BENCH!" => Some((Sfx::Crash, 0.9)),
            "OOF!" => Some((Sfx::Oof, 0.8)),
            "SCRAPE" | "BUMPED" | "GARBAGE" | "SHOVED!" => Some((Sfx::Thud, 0.8)),
            "STALL!" | "SCOOTERS" | "RICKSHAW" | "CART" => Some((Sfx::Smash, 0.8)),
            "SPLASH" => Some((Sfx::Splash, 0.6)),
            "BURNED" | "TORCHED!" | "BARRICADE!" | "VAPORISED!" => Some((Sfx::Burn, 0.7)),
            "LAUNCHED!" | "BUS!" | "TAXI!" => Some((Sfx::Crash, 0.8)),
            "EEK!" => Some((Sfx::Scatter, 0.6)),
            "SCOOTER!" => Some((Sfx::Crash, 0.9)),
            "BUFFALO!" => Some((Sfx::Snort, 1.0)),
            "POTHOLE" => Some((Sfx::KerbBump, 0.9)),
            "ZAP!" => Some((Sfx::Zap, 0.9)),
            "ROCK!" | "MOUND!" | "SHELTER!" => Some((Sfx::Crash, 0.8)),
            "STOOLS" | "FLOWERS" | "TRICYCLE" | "KIOSK!" => Some((Sfx::Smash, 0.6)),
            "JEEPNEY!" | "TRUCK!" | "CROC!" | "POST!" => Some((Sfx::Crash, 0.9)),
            "LOG!" => Some((Sfx::LogHit, 1.0)),
            "TRICYCLE!" => Some((Sfx::Crash, 0.7)),
            "SNAKE!" => Some((Sfx::Scatter, 0.7)),
            "HISS!" => Some((Sfx::Splash, 0.4)),
            "FLOOD" => Some((Sfx::Splash, 0.9)),
            "LOG LOOSE!" => Some((Sfx::LogDrop, 0.7)),
            "PING" => Some((Sfx::Spanner, 0.35)),
            "ICE!" | "SNOWBANK" => Some((Sfx::Splash, 0.5)),
            "SLIDING!" => Some((Sfx::Splash, 0.6)),
            "BOULDER!" => Some((Sfx::LogHit, 1.0)),
            "ROCKFALL!" => Some((Sfx::LogDrop, 0.8)),
            "BEAR!" | "GROWL!" => Some((Sfx::Snort, 1.0)),
            "GOAT!" | "BLEAT!" => Some((Sfx::Scatter, 0.6)),
            "TOURIST!" | "PLOUGH!" => Some((Sfx::Crash, 0.9)),
            "MELTED" => Some((Sfx::Burn, 0.5)),
            "DRUMS" | "TYRES" => Some((Sfx::Smash, 0.7)),
            "SLIPPERY" => Some((Sfx::Splash, 0.7)),
            "MOO!" => Some((Sfx::Moo, 0.8)),
            "SCATTER!" => Some((Sfx::Scatter, 0.5)),
            _ => None,
        };
        if let Some((s, v)) = sfx {
            self.audio.play(s, v);
        }
        self.score += score;
        if score < 0 {
            self.hits += 1;
            self.flash = (self.flash + 0.35).min(0.8);
        }
        self.shake += shake;
        if !label.is_empty() {
            let sy = self.car_sy - (world_pos.y - self.car.y);
            let color = if score < 0 { Color::from_hex(0xff6a4a) } else { Color::from_hex(0xa8ff7a) };
            self.floats.push(FloatText { text: label.to_string(), pos: vec2(world_pos.x, sy - 20.0), life: 1.2, color });
        } else if score > 0 {
            let sy = self.car_sy - (world_pos.y - self.car.y);
            // Spread bonuses out so a group passed together does not stack into one blob.
            let jitter = vec2(self.rng.gauss() * 26.0, self.rng.gauss() * 14.0);
            self.floats.push(FloatText { text: format!("+{}", score), pos: vec2(world_pos.x, sy) + jitter, life: 0.8, color: Color::from_hex(0xa8ff7a) });
        }
    }

    /// Things on the pavement the car can run into. Only checked near the kerb.
    fn collide_pavement(&mut self, lo: i64, hi: i64) {
        let (cc, hw, hh) = self.car.hitbox();
        let near_left = cc.x - hw < ROAD_X + 6.0;
        let near_right = cc.x + hw > ROAD_X + ROAD_W - 6.0;
        if !near_left && !near_right {
            return;
        }
        let factor = self.car.impact_factor();
        let forward_px = self.car.speed * PX_PER_KMH;
        struct Hit { label: &'static str, score: i64, pos: Vec2, solid: Solidity, wreck: Option<(i64, usize, bool)> }
        let mut found: Option<Hit> = None;
        for idx in lo..=hi {
            let Some(plan) = self.road.plan_of(idx) else { continue };
            for (i, k) in plan.kerb.iter().enumerate() {
                if k.wrecked || (k.wy - cc.y).abs() > 140.0 {
                    continue;
                }
                let solid = k.kind.solidity();
                if solid == Solidity::None {
                    continue;
                }
                let pos = vec2(scenery::kerb_x(k.side), k.wy);
                if obstacles::circle_box(pos, k.kind.radius(), cc, hw, hh) {
                    found = Some(Hit { label: k.kind.label(), score: if solid == Solidity::Splash { 0 } else { -30 }, pos, solid, wreck: Some((idx, i, false)) });
                    break;
                }
            }
            if found.is_some() {
                break;
            }
            for &py in &plan.poles {
                for side in 0..2 {
                    let pos = vec2(scenery::pole_x(side), py);
                    if (py - cc.y).abs() < 140.0 && obstacles::circle_box(pos, 5.0, cc, hw, hh) {
                        found = Some(Hit { label: "POLE!", score: -30, pos, solid: Solidity::Hard, wreck: None });
                    }
                }
            }
            if found.is_some() {
                break;
            }
            for (li, lot) in plan.lots.iter().enumerate() {
                if let Some((_, wy)) = lot.stall {
                    if lot.stall_wrecked || (wy - cc.y).abs() > 140.0 {
                        continue;
                    }
                    let pos = vec2(scenery::outer_x(lot.side), wy);
                    if obstacles::circle_box(pos, 14.0, cc, hw, hh) {
                        found = Some(Hit { label: "STALL!", score: -40, pos, solid: Solidity::Soft, wreck: Some((idx, li, true)) });
                        break;
                    }
                }
            }
            if found.is_some() {
                break;
            }
        }
        let Some(hit) = found else { return };
        match hit.solid {
            Solidity::Hard => {
                if self.hard_cd > 0.0 {
                    return;
                }
                self.hard_cd = 0.6;
                let sign = if hit.pos.x > cc.x { 1.0 } else { -1.0 };
                self.car.apply_damage(0.08 * factor);
                self.car.speed *= 0.45;
                self.car.lat_vel = -sign * 200.0;
                self.car.x -= sign * 6.0;
                obstacles::dust(&mut self.particles, hit.pos, &mut self.rng, 10);
                self.register_hit(hit.label, hit.score, hit.pos, 16.0);
            }
            Solidity::Soft => {
                self.car.apply_damage(0.02 * factor);
                self.car.speed *= 0.85;
                obstacles::debris(&mut self.particles, hit.pos, forward_px, &mut self.rng, &[Color::from_hex(0x8a6a3c), Color::from_hex(0xe24b3b), Color::from_hex(0xf0c33c), Color::from_hex(0x2e2c2a), Color::from_hex(0x3a8fd9)]);
                if let Some((idx, i, is_stall)) = hit.wreck {
                    if let Some(plan) = self.road.plan_mut(idx) {
                        if is_stall {
                            plan.lots[i].stall_wrecked = true;
                        } else {
                            plan.kerb[i].wrecked = true;
                        }
                    }
                }
                self.register_hit(hit.label, hit.score, hit.pos, 8.0);
            }
            Solidity::Splash => {
                if let Some((idx, i, _)) = hit.wreck {
                    if let Some(plan) = self.road.plan_mut(idx) {
                        plan.kerb[i].wrecked = true;
                    }
                }
                for _ in 0..18 {
                    self.particles.spawn(Particle {
                        pos: hit.pos + vec2(self.rng.gauss() * 6.0, self.rng.gauss() * 6.0),
                        vel: vec2(self.rng.gauss() * 160.0, forward_px * 0.3 + self.rng.gauss() * 80.0),
                        life: self.rng.range(0.3, 0.7),
                        max_life: 0.7,
                        size0: 3.0,
                        size1: 1.0,
                        c0: Color::new(0.55, 0.62, 0.72, 0.8),
                        c1: Color::new(0.55, 0.62, 0.72, 0.0),
                        drag: 2.0,
                    additive: false,
                    });
                }
                self.register_hit("SPLASH", 0, hit.pos, 2.0);
            }
            Solidity::None => {}
        }
    }

    fn read_input(&self) -> Input {
        if self.auto {
            // Lane-following test driver: wanders between lanes, flat out.
            let t = self.time;
            let target_x = ROAD_X + LANE_W * 1.5 + (t * 0.35).sin() * LANE_W * 0.9;
            let steer = ((target_x - self.car.x) / 60.0 - self.car.lat_vel / 400.0).clamp(-1.0, 1.0);
            return Input { throttle: true, brake: false, steer };
        }
        let mut steer = 0.0;
        if is_key_down(KeyCode::Left) || is_key_down(KeyCode::A) {
            steer -= 1.0;
        }
        if is_key_down(KeyCode::Right) || is_key_down(KeyCode::D) {
            steer += 1.0;
        }
        Input {
            throttle: is_key_down(KeyCode::Up) || is_key_down(KeyCode::W),
            brake: is_key_down(KeyCode::Down) || is_key_down(KeyCode::S),
            steer,
        }
    }

    /// One fixed simulation step.
    pub fn tick(&mut self, dt: f32) {
        self.time += dt;
        let (lo, hi) = self.visible_chunks();
        self.ambient.sync(lo, hi, &self.road);
        let (car_y, car_sy) = (self.car.y, self.car_sy);
        self.ambient.update(dt, car_y, car_sy, lo, hi, &self.road, &mut self.particles);
        self.particles.update(dt);
        if self.state == State::Title {
            // Attract mode: the city rolls by slowly behind the title.
            self.car.speed = 38.0;
            self.car.y += self.car.speed * PX_PER_KMH * dt;
            self.car_sy = approach(self.car_sy, VH * 0.66, 60.0 * dt);
        }
        if self.state != State::Playing {
            return;
        }
        let input = self.read_input();
        let dist_before = self.car.distance_m();
        let y_before = self.car.y;
        self.car.update(&input, dt);
        for (kind, _) in self.road.crossed(y_before, self.car.y) {
            let speed_t = (self.car.speed / MAX_SPEED).clamp(0.2, 1.0);
            match kind {
                scenery::Feature::Rail => {
                    self.shake += 7.0 * speed_t;
                    self.audio.play(Sfx::KerbBump, 0.9);
                    for w in self.car.rear_wheels() {
                        obstacles::dust(&mut self.particles, w, &mut self.rng, 3);
                    }
                }
                scenery::Feature::River { .. } => {
                    self.shake += 3.0 * speed_t;
                    self.audio.play(Sfx::KerbBump, 0.5);
                }
                _ => {}
            }
        }
        self.elapsed += dt;
        // Ten points per 100 m, on top of hit penalties and bonuses.
        let (a, b) = ((dist_before / 100.0).floor(), (self.car.distance_m() / 100.0).floor());
        if b > a {
            self.score += 10 * (b - a) as i64;
        }
        self.hard_cd = (self.hard_cd - dt).max(0.0);
        self.flash = (self.flash - dt * 1.8).max(0.0);
        for f in &mut self.floats {
            f.life -= dt;
            f.pos.y -= 40.0 * dt;
        }
        self.floats.retain(|f| f.life > 0.0);

        // Mounting the kerb at speed is a jolt in itself.
        if self.car.kerb_bump > 0.0 {
            let b = self.car.kerb_bump;
            self.car.apply_damage(0.004 * b);
            self.shake += 5.0 * b;
            self.audio.play(Sfx::KerbBump, 0.4 + 0.4 * b);
            for w in self.car.rear_wheels() {
                obstacles::dust(&mut self.particles, w, &mut self.rng, 4);
            }
        }

        // Obstacles on the road.
        let mut events: Vec<HitEvent> = Vec::new();
        let theme_ptr: *const Theme = &self.theme;
        // SAFETY: the theme is never mutated while obstacles run; this only
        // sidesteps borrowing `self` twice for a read-only reference.
        let theme = unsafe { &*theme_ptr };
        let fx = self.run_weapon(dt);
        self.flame_on = fx.flame.is_some();
        // Side roads feed traffic into the road as you reach them.
        let mut junctions = Vec::new();
        for idx in lo..=hi + 1 {
            let feature = match self.road.plan_of(idx) {
                Some(plan) => plan.feature.as_ref().map(|f| (f.kind, f.wy)),
                None => {
                    let entry = self.junction_cache.entry(idx).or_insert_with(|| scenery::plan(idx, theme).feature.as_ref().map(|f| (f.kind, f.wy)));
                    *entry
                }
            };
            if let Some((kind, wy)) = feature {
                match kind {
                    scenery::Feature::SideRoad { side, .. } => junctions.push((idx, side, wy)),
                    scenery::Feature::Crossroad { .. } => junctions.push((idx, (idx % 2) as usize, wy)),
                    _ => {}
                }
            }
        }
        self.junction_cache.retain(|k, _| *k >= lo);
        self.obstacles.junction_traffic(&junctions, self.car.y, theme, &mut events);
        self.obstacles.update(dt, &mut self.car, &mut self.particles, theme, &fx, &mut events);
        self.pickups.tick(dt);
        self.pickups.update(self.car.y, self.car.damage, self.car.y + VH * 0.85 + 140.0);
        self.collect_pickups();
        for ev in events {
            if ev.label == "SHOT" {
                self.audio.play(Sfx::Crate, 0.5);
                continue;
            }
            if ev.label == "SNAP" {
                self.audio.play(Sfx::WireSnap, 0.8);
                continue;
            }
            if ev.label == "HORN" || ev.label == "MOO" {
                let dist = ((ev.pos.y - self.car.y).abs() / 700.0).clamp(0.0, 1.0);
                let (s, v) = match (ev.label, ev.kind) {
                    ("HORN", Kind::Scooter) => (Sfx::ScooterHorn, 0.5),
                    ("HORN", _) => (Sfx::Horn, 0.45),
                    (_, Kind::Buffalo | Kind::Rhino | Kind::Bear) => (Sfx::Snort, 0.9),
                    _ => (Sfx::Moo, 0.8),
                };
                self.audio.play(s, v * (1.0 - dist * 0.7));
                continue;
            }
            self.register_hit(ev.label, ev.score, ev.pos, ev.shake);
        }

        // People on the pavement, and the furniture there.
        let (cc, hw, hh) = self.car.hitbox();
        let speed = self.car.speed;
        let factor = self.car.impact_factor();
        let walker_hits = self.ambient.collide(cc, hw + if fx.shield { 14.0 } else { 0.0 }, hh, speed, fx.shield);
        for pos in walker_hits {
            if fx.shield {
                self.register_hit("SCATTER!", 50, pos, 2.0);
            } else {
                self.car.apply_damage(0.025 * factor);
                self.car.speed = (self.car.speed - 10.0).max(0.0);
                self.register_hit("OOF!", -50, pos, 6.0);
            }
        }
        // Nitro exhaust.
        if self.car.boost > 0.0 && self.car.speed > 20.0 {
            for w in self.car.rear_wheels() {
                self.particles.spawn(Particle {
                    pos: vec2(w.x + self.rng.gauss() * 3.0, w.y - 10.0),
                    vel: vec2(self.rng.gauss() * 30.0, -self.car.speed * PX_PER_KMH * 0.5 - 100.0),
                    life: 0.3,
                    max_life: 0.3,
                    size0: 6.0,
                    size1: 2.0,
                    c0: Color::new(0.5, 0.8, 1.0, 0.9),
                    c1: Color::new(0.2, 0.4, 1.0, 0.0),
                    drag: 1.0,
                additive: false,
                });
            }
        }
        self.collide_pavement(lo, hi);

        // Surface effects: dust on dirt, spray in floodwater.
        match crate::surface::at(self.car.y) {
            crate::surface::Surface::Dirt => {
                if self.car.speed > 20.0 {
                    for w in self.car.rear_wheels() {
                        if self.rng.chance(0.3) {
                            obstacles::dust(&mut self.particles, w - vec2(0.0, 10.0), &mut self.rng, 1);
                        }
                    }
                }
            }
            crate::surface::Surface::Flood => {
                if self.car.speed > 15.0 && self.rng.chance(0.9) {
                    self.particles.spawn(Particle { pos: vec2(self.car.x + self.rng.gauss() * 26.0, self.car.y - 40.0), vel: vec2(self.rng.gauss() * 160.0, -self.car.speed * PX_PER_KMH * 0.2 + self.rng.gauss() * 60.0), life: 0.45, max_life: 0.45, size0: 4.0, size1: 8.0, c0: Color::new(0.7, 0.8, 0.9, 0.85), c1: Color::new(0.6, 0.7, 0.85, 0.0), drag: 2.0, additive: false });
                }
            }
            _ => {}
        }
        if self.theme.alpine && self.rng.chance(0.7) {
            // Snow, drifting down and streaming past as the car moves.
            self.particles.spawn(Particle {
                pos: vec2(self.rng.range(-60.0, VW + 60.0), self.car.y + self.rng.range(100.0, 760.0)),
                vel: vec2(self.rng.gauss() * 12.0 + 10.0, -self.rng.range(40.0, 90.0)),
                life: 4.0,
                max_life: 4.0,
                size0: 2.8,
                size1: 2.0,
                c0: Color::new(1.0, 1.0, 1.0, 0.85),
                c1: Color::new(1.0, 1.0, 1.0, 0.0),
                drag: 0.0,
                additive: false,
            });
        }
        if self.theme.mist && self.rng.chance(0.06) {
            self.particles.spawn(Particle {
                pos: vec2(self.rng.range(-100.0, VW + 100.0), self.car.y + self.rng.range(-200.0, 700.0)),
                vel: vec2(self.rng.range(6.0, 18.0), self.rng.gauss() * 4.0),
                life: 6.0,
                max_life: 6.0,
                size0: 50.0,
                size1: 130.0,
                c0: Color::new(0.85, 0.9, 0.85, 0.14),
                c1: Color::new(0.85, 0.9, 0.85, 0.0),
                drag: 0.0,
            additive: false,
            });
        }
        // A car that drove through a barricade burns for a while.
        if self.car.on_fire > 0.0 {
            self.car.apply_damage(0.012 * dt);
            for _ in 0..2 {
                let hot = self.rng.chance(0.6);
                self.particles.spawn(Particle {
                    pos: vec2(self.car.x + self.rng.gauss() * 14.0, self.car.y + self.rng.gauss() * 30.0),
                    vel: vec2(self.rng.gauss() * 30.0, -self.car.speed * PX_PER_KMH * 0.3 + self.rng.range(20.0, 60.0)),
                    life: if hot { 0.3 } else { 1.0 },
                    max_life: if hot { 0.3 } else { 1.0 },
                    size0: if hot { 9.0 } else { 7.0 },
                    size1: if hot { 3.0 } else { 26.0 },
                    c0: if hot { Color::new(1.0, 0.75, 0.2, 0.95) } else { Color::new(0.12, 0.11, 0.1, 0.5) },
                    c1: if hot { Color::new(1.0, 0.25, 0.0, 0.0) } else { Color::new(0.1, 0.1, 0.1, 0.0) },
                    drag: 0.8,
                additive: false,
                });
            }
        }
        // A battered car smokes, then burns.
        if self.car.damage > 0.6 && self.rng.chance((self.car.damage - 0.6) * 1.5) {
            let hot = self.car.damage > 0.85;
            self.particles.spawn(Particle {
                pos: vec2(self.car.x + self.rng.gauss() * 10.0, self.car.y + 44.0),
                vel: vec2(self.rng.gauss() * 25.0, -self.car.speed * PX_PER_KMH * 0.3 + self.rng.gauss() * 20.0),
                life: 1.2,
                max_life: 1.2,
                size0: if hot { 4.0 } else { 5.0 },
                size1: 26.0,
                c0: if hot { Color::new(1.0, 0.55, 0.15, 0.8) } else { Color::new(0.25, 0.25, 0.27, 0.6) },
                c1: Color::new(0.2, 0.2, 0.2, 0.0),
                drag: 1.0,
            additive: false,
            });
        }
        if self.car.wrecked {
            if self.wreck_timer == 0.0 {
                self.audio.play(Sfx::Wreck, 1.0);
            }
            self.wreck_timer += dt;
            if self.wreck_timer > 1.4 {
                self.state = State::Wrecked;
            }
        }

        // Effects from driving.
        let speed_t = self.car.speed / MAX_SPEED;
        if self.car.lat_vel.abs() > 360.0 && self.car.speed > 45.0 {
            for w in self.car.rear_wheels() {
                if self.rng.chance(0.6) {
                    self.particles.spawn(Particle {
                        pos: w + vec2(self.rng.gauss() * 4.0, 0.0),
                        vel: vec2(-self.car.lat_vel * 0.15 + self.rng.gauss() * 30.0, -self.rng.range(20.0, 80.0)),
                        life: 0.7,
                        max_life: 0.7,
                        size0: 5.0,
                        size1: 22.0,
                        c0: Color::new(0.85, 0.85, 0.85, 0.55),
                        c1: Color::new(0.8, 0.8, 0.8, 0.0),
                        drag: 2.0,
                    additive: false,
                    });
                }
            }
        }
        if self.car.off_road && self.car.speed > 10.0 {
            for w in self.car.rear_wheels() {
                if self.rng.chance(0.25 + speed_t * 0.35) {
                    self.particles.spawn(Particle {
                        pos: w + vec2(self.rng.gauss() * 10.0, self.rng.gauss() * 8.0),
                        vel: vec2(self.rng.gauss() * 90.0, -self.rng.range(40.0, 140.0) - self.car.speed * 2.0),
                        life: self.rng.range(0.5, 1.1),
                        max_life: 1.1,
                        size0: 6.0,
                        size1: 30.0,
                        c0: alpha(self.theme.dust, 0.6),
                        c1: alpha(self.theme.dust, 0.0),
                        drag: 1.5,
                    additive: false,
                    });
                }
            }
        }

        // Camera shake: rumble off-road, jolt on wall hits.
        let rumble = if self.car.off_road { 1.2 + speed_t * 3.0 } else { 0.0 };
        self.shake = (self.shake + self.car.wall_hit * 14.0).max(rumble);
        self.shake = approach(self.shake, rumble, 40.0 * dt);
        self.shake_off = vec2(self.rng.gauss() * self.shake, self.rng.gauss() * self.shake);

        // Camera leads the car more as speed rises.
        let target_sy = lerp(0.64, 0.80, speed_t) * VH;
        self.car_sy = approach(self.car_sy, target_sy, 90.0 * dt);

        if self.car.distance_m() >= LEVEL_LENGTH_M {
            self.state = State::Finished;
            self.audio.play(Sfx::Finish, 0.9);
            let time_bonus = ((420.0 - self.elapsed).max(0.0) * 25.0) as i64;
            self.score += time_bonus;
        }
    }

    /// Test harness: start just short of the first road feature of a kind.
    pub fn debug_find_feature(&mut self, name: &str) {
        for idx in 2..400 {
            let plan = scenery::plan(idx, &self.theme);
            if let Some(f) = &plan.feature {
                let hit = match (name, f.kind) {
                    ("river", scenery::Feature::River { .. }) => true,
                    ("rail", scenery::Feature::Rail) => true,
                    ("cross", scenery::Feature::Crossroad { .. }) => true,
                    ("side", scenery::Feature::SideRoad { .. }) => true,
                    _ => false,
                };
                if hit {
                    self.car.y = f.wy - 420.0;
                    return;
                }
            }
        }
    }

    /// Test harness: start with a weapon or nitro.
    pub fn debug_loadout(&mut self, weapon: Option<&str>, nitro: bool) {
        self.weapon = match weapon {
            Some("flame") => Some(Weapon::Flamethrower { fuel: FLAME_FUEL }),
            Some("shield") | Some("bumper") => Some(Weapon::Shield { time: SHIELD_TIME }),
            _ => None,
        };
        if nitro {
            self.car.boost = NITRO_SECONDS;
        }
    }

    fn weapon_view(&self) -> Option<WeaponView> {
        match &self.weapon {
            None => None,
            Some(Weapon::Flamethrower { fuel }) => Some(WeaponView { name: "FLAMETHROWER", fraction: fuel / FLAME_FUEL, detail: format!("{:.1} s fuel", fuel), active: self.fire_held(), manual: true }),
            Some(Weapon::Shield { time }) => Some(WeaponView { name: "SHIELD", fraction: time / SHIELD_TIME, detail: format!("{:.0} s", time.ceil()), active: true, manual: false }),
        }
    }

    fn fire_held(&self) -> bool {
        if self.auto {
            return (self.time * 1.3).sin() > 0.3;
        }
        is_key_down(KeyCode::Space)
    }

    /// Runs the active weapon for one tick; returns what it is doing.
    fn run_weapon(&mut self, dt: f32) -> WeaponFx {
        let mut fx = WeaponFx::default();
        let pressed = self.fire_pressed || (self.auto && self.rng.chance(0.01));
        self.fire_pressed = false;
        let held = self.fire_held();
        let (sin, cos) = self.car.tilt.sin_cos();
        let nose = vec2(self.car.x + sin * crate::car::CAR_DH * 0.5, self.car.y + cos * crate::car::CAR_DH * 0.5);
        match &mut self.weapon {
            None => {}
            Some(Weapon::Flamethrower { fuel }) => {
                if held && *fuel > 0.0 {
                    *fuel -= dt;
                    fx.flame = Some((nose, FLAME_REACH));
                    let fwd = self.car.speed * PX_PER_KMH;
                    // Smoke and embers off the end of the flame; the flame body is drawn each frame.
                    let (sx, cx) = self.car.tilt.sin_cos();
                    let tip = nose + vec2(sx, cx) * FLAME_REACH * self.rng.range(0.6, 1.0);
                    if self.rng.chance(0.5) {
                        self.particles.spawn(Particle {
                            pos: tip + vec2(self.rng.gauss() * 30.0, self.rng.gauss() * 20.0),
                            vel: vec2(self.rng.gauss() * 60.0, fwd * 0.3 + self.rng.range(40.0, 120.0)),
                            life: self.rng.range(0.6, 1.2),
                            max_life: 1.2,
                            size0: 10.0,
                            size1: 34.0,
                            c0: Color::new(0.2, 0.18, 0.16, 0.5),
                            c1: Color::new(0.15, 0.15, 0.15, 0.0),
                            drag: 1.0,
                        additive: false,
                        });
                    }
                    if self.rng.chance(0.7) {
                        self.particles.spawn(Particle {
                            pos: nose + vec2(sx, cx) * self.rng.range(40.0, FLAME_REACH) + vec2(self.rng.gauss() * 12.0, 0.0),
                            vel: vec2(self.rng.gauss() * 140.0, fwd * 0.5 + self.rng.range(100.0, 300.0)),
                            life: self.rng.range(0.3, 0.7),
                            max_life: 0.7,
                            size0: 3.0,
                            size1: 1.0,
                            c0: Color::new(1.0, 0.85, 0.3, 1.0),
                            c1: Color::new(1.0, 0.3, 0.0, 0.0),
                            drag: 1.5,
                        additive: false,
                        });
                    }
                    if *fuel <= 0.0 {
                        self.floats.push(FloatText { text: "OUT OF FUEL".into(), pos: vec2(self.car.x, self.car_sy - 90.0), life: 1.2, color: Color::from_hex(0xfff6e5) });
                        self.weapon = None;
                    }
                }
            }
            Some(Weapon::Shield { time }) => {
                // No trigger: the bubble is up from the moment the crate is collected.
                let _ = pressed;
                *time -= dt;
                fx.shield = true;
                // Blue sparks spit off the rim.
                if self.rng.chance(0.45) {
                    let a = self.rng.range(0.0, std::f32::consts::TAU);
                    let r = crate::car::CAR_DH * 0.72;
                    let dir = vec2(a.cos(), a.sin());
                    self.particles.spawn(Particle {
                        pos: vec2(self.car.x, self.car.y) + vec2(dir.x * r, -dir.y * r * 1.06),
                        vel: vec2(dir.x, -dir.y) * self.rng.range(60.0, 180.0) + vec2(0.0, self.car.speed * PX_PER_KMH * 0.25),
                        life: self.rng.range(0.15, 0.35),
                        max_life: 0.35,
                        size0: 3.0,
                        size1: 0.5,
                        c0: Color::new(0.75, 0.93, 1.0, 1.0),
                        c1: Color::new(0.3, 0.7, 1.0, 0.0),
                        drag: 2.5,
                        additive: true,
                    });
                }
                if *time <= 0.0 {
                    self.floats.push(FloatText { text: "SHIELD DOWN".into(), pos: vec2(self.car.x, self.car_sy - 90.0), life: 1.2, color: Color::from_hex(0xfff6e5) });
                    self.weapon = None;
                }
            }
        }
        fx
    }

    fn collect_pickups(&mut self) {
        let (cc, hw, hh) = self.car.hitbox();
        for p in self.pickups.collect(cc, hw, hh) {
            let label = p.kind.label();
            let mut score = 0;
            match p.kind {
                PickupKind::Flamethrower => self.weapon = Some(Weapon::Flamethrower { fuel: FLAME_FUEL }),
                PickupKind::Shield => {
                    self.weapon = Some(Weapon::Shield { time: SHIELD_TIME });
                    self.audio.play(Sfx::ShieldUp, 0.7);
                }
                PickupKind::Coin => score = 50,
                PickupKind::Note => score = 200,
                PickupKind::Spanner => {
                    self.car.damage = (self.car.damage - 0.25).max(0.0);
                    self.car.wrecked = false;
                    score = 25;
                }
                PickupKind::Nitro => {
                    self.car.boost = NITRO_SECONDS;
                    score = 25;
                }
            }
            self.score += score;
            let sfx = match p.kind {
                PickupKind::Flamethrower | PickupKind::Shield => Sfx::Crate,
                PickupKind::Coin => Sfx::Coin,
                PickupKind::Note => Sfx::Note,
                PickupKind::Spanner => Sfx::Spanner,
                PickupKind::Nitro => Sfx::Nitro,
            };
            self.audio.play(sfx, 0.7);
            let sy = self.car_sy - (p.pos.y - self.car.y);
            let color = match p.kind {
                PickupKind::Coin | PickupKind::Note => Color::from_hex(0xffd84a),
                PickupKind::Spanner => Color::from_hex(0x7af0a8),
                PickupKind::Nitro => Color::from_hex(0x7ad0ff),
                _ => Color::from_hex(0xfff6e5),
            };
            self.floats.push(FloatText { text: label.to_string(), pos: vec2(p.pos.x, sy - 16.0), life: 1.1, color });
            // A little sparkle.
            for _ in 0..10 {
                self.particles.spawn(Particle {
                    pos: p.pos,
                    vel: vec2(self.rng.gauss() * 120.0, self.rng.gauss() * 120.0),
                    life: 0.5,
                    max_life: 0.5,
                    size0: 3.0,
                    size1: 0.5,
                    c0: color,
                    c1: alpha(color, 0.0),
                    drag: 2.0,
                additive: false,
                });
            }
        }
    }

    pub fn debug_counts(&self) -> String {
        let (w, c) = self.ambient.counts();
        format!(
            "obstacles={} [{}] particles={} floats={} walkers={} crows={} car.y={:.0} speed={:.0} dmg={:.2} state={}",
            self.obstacles.items.len(),
            self.obstacles.debug_summary(self.car.y),
            self.particles.items.len(),
            self.floats.len(),
            w,
            c,
            self.car.y,
            self.car.speed,
            self.car.damage,
            match self.state { State::Playing => "playing", State::Wrecked => "wrecked", _ => "other" }
        )
    }

    fn visible_chunks(&self) -> (i64, i64) {
        let y_lo = self.car.y - (VH - self.car_sy) - 40.0;
        let y_hi = self.car.y + self.car_sy + 40.0;
        Road::chunk_range(y_lo, y_hi)
    }

    /// Bake what is needed, draw the whole scene into the virtual-resolution
    /// render target, then blit it letterboxed to the window.
    pub fn draw(&mut self) {
        let car_y = self.car.y;
        let car_sy = self.car_sy;
        let (lo, hi) = self.visible_chunks();
        self.road.ensure(lo, hi, &self.theme);

        let shake = self.shake_off;
        let base_off = crate::curve::offset(car_y);
        let to_screen_y = move |wy: f32| car_sy - (wy - car_y) + shake.y;
        let shear = move |wy: f32| crate::curve::offset(wy) - base_off + shake.x;
        let to_screen = move |p: Vec2| vec2(p.x + crate::curve::offset(p.y) - base_off + shake.x, car_sy - (p.y - car_y) + shake.y);

        let cam = Camera2D { render_target: Some(self.scene.clone()), ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, VW, VH)) };
        set_camera(&cam);
        clear_background(self.theme.ground);
        self.road.draw(lo, hi, to_screen_y, &shear);
        self.road.draw_water(lo, hi, &self.theme, self.time, &to_screen);
        self.ambient.draw_ground(&to_screen);
        self.obstacles.draw(&to_screen, self.time);
        self.pickups.draw(&to_screen, self.time);
        self.draw_weapon_under_car(&to_screen);
        self.car.draw(self.car.x + shake.x, car_sy + shake.y, crate::curve::angle(car_y));
        self.draw_weapon_over_car(&to_screen);
        self.particles.draw(to_screen);
        self.road.draw_overhead(lo, hi, &self.theme, self.time, &to_screen);
        self.ambient.draw_air(&to_screen);

        if self.flash > 0.0 {
            let a = self.flash * 0.5;
            let red = Color::new(0.9, 0.1, 0.05, a);
            gradient_v(0.0, 0.0, VW, 90.0, red, alpha(red, 0.0));
            gradient_v(0.0, VH - 90.0, VW, 90.0, alpha(red, 0.0), red);
            gradient_h(0.0, 0.0, 90.0, VH, red, alpha(red, 0.0));
            gradient_h(VW - 90.0, 0.0, 90.0, VH, alpha(red, 0.0), red);
        }
        for f in &self.floats {
            let a = (f.life * 2.0).min(1.0);
            self.hud.text_center(&f.text, f.pos.x + 2.0, f.pos.y + 2.0, 22, alpha(BLACK, a * 0.6));
            self.hud.text_center(&f.text, f.pos.x, f.pos.y, 22, alpha(f.color, a));
        }
        self.hud.draw(&HudData {
            theme: &self.theme,
            distance_m: self.car.distance_m(),
            speed: self.car.speed,
            damage: self.car.damage,
            score: self.score,
            elapsed: self.elapsed,
            weapon: self.weapon_view(),
            nitro: self.car.boost,
        });
        self.draw_overlay();
        set_default_camera();

        // Audio follows the car once per frame.
        let frame_dt = get_frame_time().min(0.1);
        let playing = self.state == State::Playing;
        let skid = if playing { ((self.car.lat_vel.abs() - 300.0) / 260.0).clamp(0.0, 1.0) * (self.car.speed / 60.0).clamp(0.0, 1.0) } else { 0.0 };
        self.audio.set_music(self.state != State::Paused);
        self.audio.update(frame_dt, skid, playing && self.flame_on, self.state != State::Paused);

        // Blit, through the post-processing shader when it compiled.
        clear_background(BLACK);
        let (sw, sh) = (screen_width(), screen_height());
        let scale = (sw / VW).min(sh / VH);
        let (dw, dh) = (VW * scale, VH * scale);
        let speed_t = self.car.speed / MAX_SPEED;
        if let Some(post) = &self.post {
            post.begin(self.time, 0.35 + 0.65 * speed_t, if self.state == State::Wrecked { 1.0 } else { 0.0 }, if self.flame_on && playing { 1.0 } else { 0.0 }, if self.theme.alpine { 1.0 } else { 0.0 }, self.still);
        }
        draw_texture_ex(
            &self.scene.texture,
            ((sw - dw) / 2.0).floor(),
            ((sh - dh) / 2.0).floor(),
            WHITE,
            DrawTextureParams { dest_size: Some(vec2(dw, dh)), flip_y: RT_FLIP, ..Default::default() },
        );
        if let Some(post) = &self.post {
            post.end();
        }
    }

    /// The flame itself: a jittering cone of layered discs from the nozzle,
    /// white-hot at the core, orange in the middle, red and smoky at the edge.
    fn draw_weapon_under_car(&self, to_screen: &dyn Fn(Vec2) -> Vec2) {
        if let Some(Weapon::Flamethrower { fuel }) = &self.weapon {
            if *fuel > 0.0 && self.fire_held() && self.state == State::Playing {
                let (sin, cos) = self.car.tilt.sin_cos();
                let dir = vec2(sin, cos);
                let side = vec2(cos, -sin);
                let base = vec2(self.car.x, self.car.y + crate::car::CAR_DH * 0.5);
                let _ = crate::curve::angle(self.car.y);
                let t = self.time;
                // Heat haze on the tarmac.
                let mid = to_screen(base + dir * FLAME_REACH * 0.55);
                soft_ellipse(mid.x, mid.y, 90.0, 150.0, Color::new(1.0, 0.5, 0.1, 0.10), 3);
                let n = 16;
                for pass in 0..3 {
                    for i in 0..n {
                        let f = (i as f32 + 0.5) / n as f32;
                        let wobble = ((t * 31.0 + i as f32 * 1.7).sin() + (t * 19.0 - i as f32 * 0.9).cos()) * 0.5;
                        let along = f * FLAME_REACH + (t * 60.0 + i as f32 * 2.1).sin() * 6.0;
                        let p = to_screen(base + dir * along + side * wobble * (6.0 + f * 26.0));
                        let r = (7.0 + f * 30.0) * (1.0 + 0.12 * (t * 45.0 + i as f32).sin());
                        let fade = 1.0 - f * f;
                        match pass {
                            0 => draw_circle(p.x, p.y, r, Color::new(0.85, 0.2, 0.05, 0.35 * fade + 0.1)),
                            1 => draw_circle(p.x, p.y, r * 0.66, Color::new(1.0, 0.55, 0.1, 0.7 * fade + 0.1)),
                            _ => draw_circle(p.x, p.y, r * 0.36 * (1.2 - f), Color::new(1.0, 0.97, 0.75, 0.9 * fade)),
                        }
                    }
                }
            }
        }
    }

    /// The shield bubble and the flamethrower nozzle.
    fn draw_weapon_over_car(&self, to_screen: &dyn Fn(Vec2) -> Vec2) {
        let ra = crate::curve::angle(self.car.y);
        let (sin, cos) = (self.car.tilt + ra).sin_cos();
        let nose_w = vec2(self.car.x + sin * crate::car::CAR_DH * 0.5, self.car.y + cos * crate::car::CAR_DH * 0.5);
        let nose = to_screen(nose_w);
        match &self.weapon {
            Some(Weapon::Shield { time }) => {
                // A see-through blue bubble: soft fill, a bright rim, a highlight
                // that drifts round, and a flicker in the last seconds.
                let c = to_screen(vec2(self.car.x, self.car.y));
                let breathe = 1.0 + 0.03 * (self.time * 4.0).sin();
                let r = crate::car::CAR_DH * 0.72 * breathe;
                let fade = if *time < 2.5 { 0.55 + 0.45 * (self.time * 22.0).sin() } else { 1.0 };
                let blue = Color::from_hex(0x4fc3ff);
                let cyan = Color::from_hex(0xa8ecff);
                let ry = r * 1.06;
                let flick = 0.85 + 0.15 * (self.time * 37.0).sin() * (self.time * 23.0).cos();
                // Soft glow halo outside the rim, then the translucent body.
                for i in 1..=4 {
                    let k = 1.0 + 0.07 * i as f32;
                    draw_ellipse(c.x, c.y, r * k, ry * k, 0.0, alpha(blue, 0.06 * fade * flick));
                }
                draw_ellipse(c.x, c.y, r, ry, 0.0, alpha(blue, 0.2 * fade));
                draw_ellipse(c.x, c.y, r * 0.8, ry * 0.86, 0.0, alpha(cyan, 0.07 * fade));
                // Rim: a hot bright line with a wider glow under it.
                draw_ellipse_lines(c.x, c.y, r, ry, 0.0, 7.0, alpha(blue, 0.35 * fade * flick));
                draw_ellipse_lines(c.x, c.y, r, ry, 0.0, 3.0, alpha(cyan, 0.95 * fade));
                draw_ellipse_lines(c.x, c.y, r, ry, 0.0, 1.2, alpha(WHITE, 0.8 * fade * flick));
                draw_ellipse_lines(c.x, c.y, r + 5.0, ry + 5.0, 0.0, 1.0, alpha(blue, 0.3 * fade));
                // Crackling arcs: short jagged bolts that skitter round the rim, redrawn many times a second.
                let mut lr = crate::rng::Rng::new((self.time * 28.0) as u64 + 77);
                for _ in 0..7 {
                    let a0 = lr.range(0.0, std::f32::consts::TAU);
                    let len = lr.range(0.25, 0.75);
                    let segs = 6;
                    let mut prev: Option<Vec2> = None;
                    let bright = lr.range(0.5, 1.0) * fade;
                    for k in 0..=segs {
                        let a = a0 + len * k as f32 / segs as f32;
                        let jit = if k == 0 || k == segs { 0.0 } else { lr.gauss() * 0.08 };
                        let p = vec2(c.x + a.cos() * r * (1.0 + jit), c.y + a.sin() * ry * (1.0 + jit));
                        if let Some(q) = prev {
                            draw_line(q.x, q.y, p.x, p.y, 4.0, alpha(blue, 0.25 * bright));
                            draw_line(q.x, q.y, p.x, p.y, 1.5, alpha(WHITE, 0.9 * bright));
                        }
                        prev = Some(p);
                    }
                }
                // Inner arcs licking across the bubble now and then.
                if lr.chance(0.35) {
                    let a = lr.range(0.0, std::f32::consts::TAU);
                    let b = a + lr.range(1.2, 2.6);
                    let p0 = vec2(c.x + a.cos() * r, c.y + a.sin() * ry);
                    let p1 = vec2(c.x + b.cos() * r, c.y + b.sin() * ry);
                    let mut prev = p0;
                    for k in 1..=5 {
                        let t = k as f32 / 5.0;
                        let mut p = p0.lerp(p1, t);
                        if k < 5 {
                            p += vec2(lr.gauss() * 9.0, lr.gauss() * 9.0);
                        }
                        draw_line(prev.x, prev.y, p.x, p.y, 3.0, alpha(blue, 0.2 * fade));
                        draw_line(prev.x, prev.y, p.x, p.y, 1.0, alpha(cyan, 0.6 * fade));
                        prev = p;
                    }
                }
                // Two glints drifting round the rim.
                for (off, sz) in [(0.0, 10.0), (2.4, 6.0)] {
                    let a = self.time * 1.6 + off;
                    let (gy, gx) = a.sin_cos();
                    draw_ellipse(c.x + gx * r * 0.8, c.y + gy * ry * 0.8, sz, sz * 0.45, a, alpha(WHITE, 0.6 * fade));
                }
            }
            Some(Weapon::Flamethrower { .. }) => {
                draw_rectangle_ex(nose.x, nose.y - 2.0, 10.0, 8.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: ang_total(self), color: Color::from_hex(0x3a3a40) });
                draw_rectangle_ex(nose.x, nose.y - 5.0, 6.0, 5.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: ang_total(self), color: Color::from_hex(0x8a8f98) });
            }
            None => {}
        }
    }

    fn draw_overlay(&self) {
        let ink = Color::from_hex(0xfff6e5);
        let amber = Color::from_hex(0xf0a132);
        let dim = alpha(ink, 0.7);
        match self.state {
            State::Title => {
                let cx = VW / 2.0;
                gradient_v(0.0, 0.0, VW, VH, Color::new(0.02, 0.02, 0.05, 0.82), Color::new(0.12, 0.05, 0.02, 0.72));
                // Title band.
                gradient_v(0.0, 110.0, VW, 190.0, alpha(BLACK, 0.0), alpha(BLACK, 0.55));
                gradient_v(0.0, 300.0, VW, 40.0, alpha(BLACK, 0.55), alpha(BLACK, 0.0));
                draw_rectangle(cx - 330.0, 118.0, 660.0, 3.0, alpha(amber, 0.8));
                draw_rectangle(cx - 330.0, 298.0, 660.0, 3.0, alpha(amber, 0.8));
                for (i, off) in [(0, 8.0), (1, 5.0), (2, 2.5)].iter() {
                    let c = if *i == 0 { Color::from_hex(0x3a1208) } else if *i == 1 { Color::from_hex(0x7a2a0a) } else { Color::from_hex(0xb8481a) };
                    self.hud.text_center("SPEEDRUN", cx + off, 222.0 + off, 112, c);
                }
                self.hud.text_center("SPEEDRUN", cx, 222.0, 112, amber);
                // Stage badge and name.
                let badge_w = 92.0;
                let name = format!("{}, {}", self.levels[self.select].city, self.levels[self.select].country);
                let nd = measure_text(&name, Some(&self.hud.font_c), 26, 1.0);
                let total = badge_w + 16.0 + nd.width;
                let bx = cx - total / 2.0;
                rrect(bx, 250.0, badge_w, 30.0, 6.0, amber);
                self.hud.text_center(&format!("STAGE {}", self.levels[self.select].number), bx + badge_w / 2.0, 271.0, 18, Color::from_hex(0x2a1a08));
                self.hud.text_c(&name, bx + badge_w + 16.0, 272.0, 26, ink);
                self.hud.text_c_center(self.theme.tagline, cx, 318.0, 18, dim);

                // Level cards, three to a row.
                let n = self.levels.len();
                let card_w = 220.0;
                let gap = 12.0;
                let row_gap = 10.0;
                let per_row = CARDS_PER_ROW.min(n);
                let total = per_row as f32 * card_w + (per_row as f32 - 1.0) * gap;
                let x0 = cx - total / 2.0;
                let cy0 = 334.0;
                let rows = (n + CARDS_PER_ROW - 1) / CARDS_PER_ROW;
                for (i, lv) in self.levels.iter().enumerate() {
                    let x = x0 + (i % CARDS_PER_ROW) as f32 * (card_w + gap);
                    let cy = cy0 + (i / CARDS_PER_ROW) as f32 * (46.0 + row_gap);
                    let selected = i == self.select;
                    let playable = lv.status == Status::Playable;
                    let fill = if selected { alpha(amber, 0.9) } else { Color::new(0.0, 0.0, 0.0, 0.5) };
                    rrect(x, cy, card_w, 46.0, 8.0, fill);
                    if selected {
                        rrect_lines(x - 3.0, cy - 3.0, card_w + 6.0, 52.0, 10.0, 2.0, alpha(ink, 0.9));
                    } else {
                        rrect_lines(x, cy, card_w, 46.0, 8.0, 1.0, alpha(ink, 0.2));
                    }
                    let tc = if selected { Color::from_hex(0x2a1a08) } else if playable { ink } else { alpha(ink, 0.4) };
                    self.hud.text(&format!("{}", lv.number), x + 12.0, cy + 33.0, 28, tc);
                    self.hud.text(lv.city, x + 44.0, cy + 30.0, 17, tc);
                }
                let cards_bottom = cy0 + rows as f32 * (46.0 + row_gap) - row_gap;
                self.hud.text_c_center("ARROWS to choose a stage", cx, cards_bottom + 20.0, 14, dim);

                // Legend for the selected stage: what is on the road and what to do about it.
                let (lx, ly, lw, lh) = (cx - 420.0, 470.0, 840.0, 160.0);
                rrect(lx, ly, lw, lh, 12.0, Color::new(0.0, 0.0, 0.0, 0.5));
                rrect_lines(lx, ly, lw, lh, 12.0, 1.5, alpha(ink, 0.15));
                let sel = &self.levels[self.select];
                if sel.status == Status::Playable {
                    self.hud.text_c(&format!("ON THE ROAD IN {}", sel.city), lx + 24.0, ly + 24.0, 15, dim);
                    let rows = &self.theme.legend;
                    let row_h = if rows.len() > 4 { 22.0 } else { 30.0 };
                    for (i, (k, n, d)) in rows.iter().enumerate() {
                        let y = ly + 48.0 + i as f32 * row_h;
                        let sc = match k { Kind::Garbage => 0.26, Kind::Bus => 0.22, Kind::Taxi => 0.22, Kind::Tuk => 0.36, Kind::Cow => 0.36, Kind::Rhino => 0.24, Kind::Zebra => 0.3, Kind::Buffalo => 0.3, Kind::Barricade => 0.4, Kind::Pothole => 0.5, Kind::Scooter => 0.5, Kind::Wire => 0.9, Kind::Jeepney => 0.18, Kind::Tricycle => 0.45, Kind::LumberTruck => 0.22, Kind::Croc => 0.26, Kind::Snake => 0.34, Kind::Log => 0.3, Kind::Flood => 0.7, Kind::Ice => 0.2, Kind::IceSheet => 0.9, Kind::Rock => 0.6, Kind::Goat => 0.85, Kind::Bear => 0.36, Kind::Tourist => 0.3, Kind::Plough => 0.2, _ => 0.45 };
                        self.obstacles.draw_icon(*k, vec2(lx + 42.0, y - 4.0), sc, Color::from_hex(0xe24b3b), Color::from_hex(0x6e4228));
                        self.hud.text(n, lx + 72.0, y, 15, ink);
                        self.hud.text_c(d, lx + 160.0, y, 14, dim);
                    }
                    let wx = lx + lw / 2.0 + 10.0;
                    self.hud.text_c("WEAPON CRATES", wx + 14.0, ly + 24.0, 15, dim);
                    self.pickups.draw_icon(PickupKind::Flamethrower, vec2(wx + 32.0, ly + 62.0), 1.0);
                    self.hud.text("Flamethrower", wx + 60.0, ly + 56.0, 16, ink);
                    self.hud.text_c(self.theme.flame_note, wx + 60.0, ly + 75.0, 14, dim);
                    self.pickups.draw_icon(PickupKind::Shield, vec2(wx + 32.0, ly + 112.0), 1.0);
                    self.hud.text("Shield", wx + 60.0, ly + 106.0, 16, ink);
                    self.hud.text_c(self.theme.shield_note, wx + 60.0, ly + 125.0, 14, dim);
                    self.hud.text_c("Coins and notes for score  ·  spanner repairs  ·  nitro", wx + 14.0, ly + 150.0, 13, alpha(dim, 0.8));
                } else {
                    self.hud.text_center(&format!("{}, {}", sel.city, sel.country), cx, ly + 70.0, 26, alpha(ink, 0.6));
                    self.hud.text_c_center(sel.blurb, cx, ly + 100.0, 18, dim);
                    self.hud.text_c_center("This stage is still being built.", cx, ly + 130.0, 16, alpha(amber, 0.7));
                }

                let pulse = 0.6 + 0.4 * (self.time * 3.0).sin();
                if sel.status == Status::Playable {
                    self.hud.text_center("PRESS ENTER TO DRIVE", cx, 652.0, 24, alpha(ink, pulse));
                }
                self.hud.text_c_center("Arrows or WASD to drive  ·  Space fires the flamethrower  ·  P pauses  ·  Esc menu  ·  M mutes  ·  the pavement is open, mind the trees", cx, 674.0, 14, dim);
                // Credits.
                self.hud.text_c_center("© Gideon Vos 2026  ·  www.linkedin.com/in/gideonvos", cx, 695.0, 13, alpha(ink, 0.7));
                self.hud.text_c_center("Made with Claude Opus 5.5", cx, 712.0, 12, alpha(ink, 0.55));
            }
            State::Paused => {
                draw_rectangle(0.0, 0.0, VW, VH, Color::new(0.03, 0.03, 0.05, 0.55));
                self.hud.text_center("PAUSED", VW / 2.0, VH / 2.0, 64, ink);
                self.hud.text_c_center("P to resume  ·  ESC for the menu", VW / 2.0, VH / 2.0 + 40.0, 22, dim);
            }
            State::Wrecked => {
                draw_rectangle(0.0, 0.0, VW, VH, Color::new(0.05, 0.02, 0.02, 0.62));
                let cx = VW / 2.0;
                self.hud.text_center("WRECKED", cx, 260.0, 72, Color::from_hex(0xff5a3c));
                self.hud.text_c_center(&format!("{} swallowed you after {:.2} km", self.theme.city, self.car.distance_m() / 1000.0), cx, 310.0, 26, ink);
                self.hud.text_c_center(&format!("{} collisions  ·  {}", self.hits, fmt_time(self.elapsed)), cx, 345.0, 22, dim);
                self.hud.text_center(&format!("SCORE  {}", self.score), cx, 420.0, 44, ink);
                let pulse = 0.6 + 0.4 * (self.time * 3.0).sin();
                self.hud.text_center("ENTER TO TRY AGAIN", cx, 540.0, 24, alpha(ink, pulse));
                self.hud.text_c_center("ESC for the stage select", cx, 575.0, 16, dim);
            }
            State::Finished => {
                let cx = VW / 2.0;
                gradient_v(0.0, 0.0, VW, VH, Color::new(0.02, 0.02, 0.05, 0.8), Color::new(0.1, 0.05, 0.02, 0.7));
                gradient_v(0.0, 150.0, VW, 120.0, alpha(BLACK, 0.0), alpha(BLACK, 0.5));
                gradient_v(0.0, 270.0, VW, 40.0, alpha(BLACK, 0.5), alpha(BLACK, 0.0));
                self.hud.text_center("CITY LIMITS REACHED", cx + 3.0, 243.0, 60, alpha(BLACK, 0.7));
                self.hud.text_center("CITY LIMITS REACHED", cx, 240.0, 60, amber);
                self.hud.text_c_center(self.theme.finish_blurb, cx, 282.0, 24, ink);
                // Rank.
                let (rank, blurb) = if self.elapsed < 300.0 && self.hits <= 3 {
                    ("S", "Untouchable. Mahavalli never saw you coming.")
                } else if self.elapsed < 360.0 && self.hits <= 8 {
                    ("A", "Fast and mostly clean. The cows send regards.")
                } else if self.elapsed < 450.0 && self.hits <= 16 {
                    ("B", "Solid driving. Some tuk tuks will need new paint.")
                } else {
                    ("C", "You made it. The city made you pay for it.")
                };
                draw_circle(cx - 250.0 + 4.0, 410.0 + 5.0, 64.0, alpha(BLACK, 0.5));
                draw_circle(cx - 250.0, 410.0, 64.0, Color::from_hex(0x2a1a08));
                draw_circle_lines(cx - 250.0, 410.0, 64.0, 4.0, amber);
                self.hud.text_center(rank, cx - 250.0, 440.0, 96, amber);
                self.hud.text_c_center("RANK", cx - 250.0, 332.0, 14, dim);
                // Stats.
                let (sx, sy) = (cx - 150.0, 350.0);
                rrect(sx, sy, 480.0, 150.0, 10.0, Color::new(0.0, 0.0, 0.0, 0.5));
                let rows = [
                    ("TIME", fmt_time(self.elapsed)),
                    ("COLLISIONS", format!("{}", self.hits)),
                    ("DAMAGE", format!("{:.0}%", self.car.damage * 100.0)),
                    ("SCORE", format!("{}", self.score)),
                ];
                for (i, (k, v)) in rows.iter().enumerate() {
                    let y = sy + 36.0 + i as f32 * 34.0;
                    self.hud.text_c(k, sx + 24.0, y, 16, dim);
                    let big = i == 3;
                    self.hud.text_right(v, sx + 456.0, y + if big { 4.0 } else { 0.0 }, if big { 30 } else { 22 }, if big { amber } else { ink });
                }
                self.hud.text_c_center(blurb, cx, 540.0, 20, ink);
                let pulse = 0.6 + 0.4 * (self.time * 3.0).sin();
                let next = self.level + 1;
                if next < self.levels.len() && self.levels[next].status == Status::Playable {
                    self.hud.text_center(&format!("ENTER FOR STAGE {}: {}", self.levels[next].number, self.levels[next].city), cx, 600.0, 26, alpha(ink, pulse));
                } else {
                    self.hud.text_center("ENTER TO DRIVE AGAIN", cx, 600.0, 26, alpha(ink, pulse));
                }
                self.hud.text_c_center("ESC for the stage select", cx, 640.0, 16, dim);
            }
            State::Playing => {
                // Countdown-style hint for the first seconds.
                if self.elapsed < 3.0 && self.car.speed < 5.0 {
                    let a = (1.0 - self.elapsed / 3.0).clamp(0.0, 1.0);
                    self.hud.text_center("Hold UP to go", VW / 2.0, VH * 0.42, 34, alpha(ink, a));
                }
            }
        }
    }
}

fn ang_total(g: &Game) -> f32 {
    g.car.tilt + crate::curve::angle(g.car.y)
}
