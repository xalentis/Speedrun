//! Road obstacles for every level: a distance-based director spawns kinds
//! from the theme's table ahead of the car, this module runs their
//! behaviour, resolves collisions with the car and applies weapon effects.

use crate::actors::*;
use crate::car::Car;
use crate::consts::*;
use crate::particles::{Particle, Particles};
use crate::rng::Rng;
use crate::sprites;
use crate::theme::Theme;
use crate::util::*;
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Cow,
    Ped,
    Tuk,
    Garbage,
    Rhino,
    Zebra,
    Taxi,
    Bus,
    Pipe,
    Barricade,
    Gunman,
    Bullet,
    Scooter,
    Buffalo,
    Pothole,
    Wire,
    Jeepney,
    Tricycle,
    Leak,
    Flood,
    Croc,
    Snake,
    LumberTruck,
    Log,
    /// A sheet of black ice on the road.
    Ice,
    /// A glazed stretch across the whole road with a camber that slides the car sideways.
    IceSheet,
    /// A boulder that comes down the slope and across the road.
    Rock,
    Goat,
    Bear,
    /// A slow estate car full of skiers.
    Tourist,
    /// A snowplough with a grit hopper.
    Plough,
}

pub enum JeepState {
    Driving,
    Stalling,
    Stalled(f32),
    Pushing,
}

pub enum WireState {
    Hanging,
    Falling(f32),
    Down,
}

pub enum CowState {
    Crossing,
    Standing(f32),
    Fleeing,
}

pub enum PedState {
    Waiting(f32),
    Crossing,
    Pausing(f32),
    Flung(Fling),
    Dazed(f32),
}

pub enum TaxiState {
    Cruising,
    Pulling,
    Stopped(f32),
    Merging,
}

pub enum GunState {
    Waiting,
    Firing,
    Fleeing,
}

pub enum RockState {
    /// Perched on the slope above the road.
    Waiting,
    Rolling,
    Resting,
}

pub enum Behaviour {
    Cow(CowState),
    /// People.
    Ped(PedState),
    Tuk { speed_kmh: f32, target_x: f32, lane_timer: f32, horn: f32, hit_cd: f32 },
    Taxi { speed_kmh: f32, cruise: f32, target_x: f32, state: TaxiState, horn: f32, hit_cd: f32, plan_y: f32 },
    Bus { speed_kmh: f32, hit_cd: f32 },
    Garbage,
    Pipe,
    Barricade,
    Gunman { state: GunState, timer: f32, burst: i32 },
    Bullet { vel: Vec2, life: f32 },
    Pothole,
    /// A power line that snaps off its pole and lands across the road.
    Wire { state: WireState, land: Vec2, hit_cd: f32 },
    Jeepney { speed_kmh: f32, cruise: f32, target_x: f32, state: JeepState, smoker: bool, plan_y: f32, horn: f32, hit_cd: f32 },
    /// Deep standing water across the road for `len` px.
    Flood { len: f32 },
    /// A slow truck that sheds a log now and then.
    Truck { speed_kmh: f32, next_drop: f32, logs: i32 },
    /// A log rolling back down the road, then lying still.
    Log { vy: f32 },
    Ice,
    /// `drift` is the camber: which way, and how hard, the sheet throws the car.
    IceSheet { len: f32, drift: f32 },
    /// `vx` is the roll across the road; `cd` a collision cooldown.
    Rock { state: RockState, vx: f32, cd: f32 },
}

pub struct Entity {
    pub kind: Kind,
    pub pos: Vec2,
    pub vel: Vec2,
    /// Crossing direction for animals and people: +1 = toward the right.
    pub dir: f32,
    /// Cows: x where they stop; pedestrians: x of the far pavement.
    pub stop_x: f32,
    pub behaviour: Behaviour,
    pub variant: usize,
    pub phase: f32,
    pub hit: bool,
    pub passed: bool,
    pub shirt: Color,
    pub skin: Color,
    pub scale: f32,
    pub rot: f32,
    /// Seconds on fire (0 = not burning).
    pub fire: f32,
    /// Airborne after the shield bumped it.
    pub flung: Option<Fling>,
    /// Finished: burnt out, landed on its side, or lying dazed.
    pub wrecked: bool,
    pub seen: bool,
    /// Walking to a taxi; vanishes on arrival.
    pub boarding: bool,
    /// Speed multiplier when something scared it.
    pub panic: f32,
    pub dead: bool,
    /// Index of the jeepney this person is pushing.
    pub plan_follow: Option<usize>,
}

pub struct HitEvent {
    pub kind: Kind,
    pub pos: Vec2,
    pub label: &'static str,
    pub score: i64,
    pub shake: f32,
}

/// What the player's active weapon is doing this tick.
#[derive(Default, Clone, Copy)]
pub struct WeaponFx {
    /// The shield bubble is up: everything is bumped aside, nothing hurts.
    pub shield: bool,
    /// Flame cone origin (world) and reach, when the flamethrower is firing.
    pub flame: Option<(Vec2, f32)>,
}

fn in_flame(pos: Vec2, origin: Vec2, reach: f32) -> bool {
    let dy = pos.y - origin.y;
    dy > 0.0 && dy < reach && (pos.x - origin.x).abs() < 20.0 + dy * 0.28
}

/// Half the length of a long vehicle, so the flame counts a hit on its
/// near end and not only on its centre.
fn half_len(kind: Kind) -> f32 {
    match kind {
        Kind::Bus => BUS_H * 0.5,
        Kind::LumberTruck => TRUCK_H * 0.5,
        Kind::Jeepney => JEEP_H * 0.5,
        Kind::Taxi => TAXI_H * 0.5,
        Kind::Plough => PLOUGH_H * 0.5,
        Kind::Tourist => TOUR_H * 0.5,
        _ => 0.0,
    }
}

/// Footprint (half width, half height) of something on fire, for the car to burst it.
fn burning_extent(kind: Kind) -> (f32, f32) {
    let sq = |r: f32| (r * ANIMAL_SCALE, r * ANIMAL_SCALE);
    match kind {
        Kind::Rhino => sq(34.0),
        Kind::Buffalo => sq(26.0),
        Kind::Croc => sq(24.0),
        Kind::Zebra => sq(22.0),
        Kind::Cow => sq(20.0),
        Kind::Bus => (BUS_W * 0.47, BUS_H * 0.48),
        Kind::LumberTruck => (TRUCK_W * 0.47, TRUCK_H * 0.48),
        Kind::Jeepney => (JEEP_W * 0.46, JEEP_H * 0.48),
        Kind::Taxi => (TAXI_W * 0.46, TAXI_H * 0.47),
        Kind::Tuk => (TUK_W * 0.45, TUK_H * 0.47),
        Kind::Tricycle => (TRI_W * 0.48, TRI_H * 0.47),
        Kind::Scooter => (SCOOT_W * 0.6, SCOOT_H * 0.55),
        Kind::Goat => sq(13.0),
        Kind::Bear => sq(28.0),
        Kind::Tourist => (TOUR_W * 0.46, TOUR_H * 0.47),
        Kind::Plough => (PLOUGH_W * 0.47, PLOUGH_H * 0.48),
        _ => (20.0, 20.0),
    }
}

pub struct Obstacles {
    pub items: Vec<Entity>,
    /// Chunks whose junction has already produced a vehicle.
    used_junctions: std::collections::HashSet<i64>,
    /// Burn marks left on the road: (world position, radius).
    pub scorch: Vec<(Vec2, f32)>,
    cows: Vec<RenderTarget>,
    tuks: Vec<RenderTarget>,
    garbage: Vec<RenderTarget>,
    rhino: RenderTarget,
    zebra: RenderTarget,
    jeepneys: Vec<RenderTarget>,
    tricycle: RenderTarget,
    croc: RenderTarget,
    snake: RenderTarget,
    truck: RenderTarget,
    log: RenderTarget,
    scooters: Vec<RenderTarget>,
    buffalo: RenderTarget,
    pothole: RenderTarget,
    taxis: Vec<RenderTarget>,
    buses: Vec<RenderTarget>,
    barricade: RenderTarget,
    pipe: RenderTarget,
    ice: RenderTarget,
    boulders: Vec<RenderTarget>,
    goat: RenderTarget,
    bear: RenderTarget,
    tourists: Vec<RenderTarget>,
    plough: RenderTarget,
    next_spawn_y: f32,
    tuk_behind_timer: f32,
    /// World y of the next iced road section.
    next_ice_y: f32,
    rng: Rng,
}

const COW_W: f32 = 40.0;
const COW_H: f32 = 60.0;
const TUK_W: f32 = 34.0;
const TUK_H: f32 = 56.0;
const GARB_W: f32 = 100.0;
const GARB_H: f32 = 76.0;
const GARB_R: f32 = 44.0;
const GARB_SCALE: f32 = 1.3;
const BURNOUT: f32 = 7.0;
const RHINO_W: f32 = 64.0;
const RHINO_H: f32 = 96.0;
const ZEB_W: f32 = 46.0;
const ZEB_H: f32 = 70.0;
/// Animals are drawn (and hit) this much larger than their baked sprites so
/// they read clearly at speed.
const ANIMAL_SCALE: f32 = 1.2;
const TAXI_W: f32 = 46.0;
const TAXI_H: f32 = 88.0;
const BUS_W: f32 = 58.0;
const BUS_H: f32 = 156.0;
const BAR_W: f32 = 56.0;
const BAR_H: f32 = 44.0;
const PIPE_W: f32 = 44.0;
const PIPE_H: f32 = 30.0;
const SCOOT_W: f32 = 18.0;
const SCOOT_H: f32 = 34.0;
const BUF_W: f32 = 50.0;
const BUF_H: f32 = 74.0;
const POT_W: f32 = 60.0;
const POT_H: f32 = 44.0;
const JEEP_W: f32 = 44.0;
const JEEP_H: f32 = 118.0;
const TRI_W: f32 = 30.0;
const TRI_H: f32 = 44.0;
const CROC_W: f32 = 30.0;
const CROC_H: f32 = 84.0;
const SNAKE_W: f32 = 12.0;
const SNAKE_H: f32 = 64.0;
const TRUCK_W: f32 = 60.0;
const TRUCK_H: f32 = 164.0;
const LOG_W: f32 = 100.0;
const LOG_H: f32 = 24.0;
const ICE_W: f32 = 150.0;
const ICE_H: f32 = 84.0;
const ROCK_W: f32 = 44.0;
const ROCK_H: f32 = 40.0;
const GOAT_W: f32 = 22.0;
const GOAT_H: f32 = 38.0;
const BEAR_W: f32 = 46.0;
const BEAR_H: f32 = 70.0;
const TOUR_W: f32 = 44.0;
const TOUR_H: f32 = 80.0;
const PLOUGH_W: f32 = 58.0;
const PLOUGH_H: f32 = 132.0;

fn lane_x(lane: i32) -> f32 {
    ROAD_X + LANE_W * (lane as f32 + 0.5)
}

/// Difficulty 0..1 along the level: ramps to 7 km, eases, then a hard finish.
pub fn difficulty(dist_m: f32) -> f32 {
    if dist_m < 7000.0 {
        0.15 + 0.85 * dist_m / 7000.0
    } else if dist_m < 9000.0 {
        0.55
    } else {
        1.0
    }
}

impl Obstacles {
    pub fn new(th: &Theme) -> Self {
        Obstacles {
            items: Vec::new(),
            used_junctions: std::collections::HashSet::new(),
            scorch: Vec::new(),
            cows: (0..3).map(bake_cow).collect(),
            tuks: (0..3).map(bake_tuk).collect(),
            garbage: (0..3).map(|v| bake_garbage_heap(v, th)).collect(),
            rhino: bake_rhino(),
            zebra: bake_zebra(),
            jeepneys: (0..3).map(bake_jeepney).collect(),
            tricycle: bake_tricycle(),
            croc: bake_croc(),
            snake: bake_snake(),
            truck: bake_truck(),
            log: bake_log(),
            scooters: (0..4).map(bake_scooter).collect(),
            buffalo: bake_buffalo(),
            pothole: bake_pothole(),
            taxis: (0..3).map(bake_taxi).collect(),
            buses: (0..3).map(bake_bus).collect(),
            barricade: bake_barricade(),
            pipe: bake_pipe(),
            ice: bake_ice(),
            boulders: (0..2).map(bake_boulder).collect(),
            goat: bake_goat(),
            bear: bake_bear(),
            tourists: (0..3).map(bake_tourist).collect(),
            plough: bake_plough(),
            next_spawn_y: 700.0,
            next_ice_y: 5000.0,
            tuk_behind_timer: 8.0,
            rng: Rng::new(2024),
        }
    }

    pub fn debug_summary(&self, car_y: f32) -> String {
        let mut counts = std::collections::HashMap::new();
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for e in &self.items {
            *counts.entry(format!("{:?}", e.kind)).or_insert(0) += 1;
            lo = lo.min(e.pos.y - car_y);
            hi = hi.max(e.pos.y - car_y);
        }
        let mut keys: Vec<_> = counts.iter().collect();
        keys.sort();
        let parts: Vec<String> = keys.iter().map(|(k, v)| format!("{}={}", k.to_lowercase(), v)).collect();
        format!("{} dy=[{:.0},{:.0}] next_spawn={:.0}", parts.join(" "), lo, hi, self.next_spawn_y - car_y)
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.used_junctions.clear();
        self.scorch.clear();
        self.next_spawn_y = 700.0;
        self.next_ice_y = 5000.0;
        self.tuk_behind_timer = 8.0;
    }

    fn lane_blocked(&self, lane: i32, wy: f32) -> bool {
        let lx = lane_x(lane);
        self.items.iter().any(|e| {
            let stationary = matches!(e.behaviour, Behaviour::Garbage | Behaviour::Cow(_) | Behaviour::Barricade | Behaviour::Pothole | Behaviour::Ice | Behaviour::Rock { .. }) || (e.kind == Kind::Log && e.vel.y.abs() < 1.0);
            let x = if e.kind == Kind::Cow { e.stop_x } else { e.pos.x };
            stationary && (e.pos.y - wy).abs() < 170.0 && (x - lx).abs() < LANE_W * 0.6
        })
    }

    fn free_lane(&mut self, wy: f32) -> Option<i32> {
        let mut lanes: Vec<i32> = (0..LANES as i32).filter(|l| !self.lane_blocked(*l, wy)).collect();
        // Always leave at least one lane open.
        if lanes.len() < 2 {
            return None;
        }
        let i = self.rng.range_i(0, lanes.len() as i32 - 1) as usize;
        Some(lanes.swap_remove(i))
    }

    fn pick_kind(&mut self, d: f32, th: &Theme) -> Kind {
        let total: f32 = th.spawns.iter().map(|(_, b, x)| b + x * d).sum();
        let mut roll = self.rng.range(0.0, total);
        for (k, b, x) in &th.spawns {
            roll -= b + x * d;
            if roll <= 0.0 {
                return *k;
            }
        }
        th.spawns[0].0
    }

    fn spawn(&mut self, wy: f32, d: f32, th: &Theme) {
        let kind = self.pick_kind(d, th);
        self.spawn_kind(kind, wy, th);
    }

    fn spawn_kind(&mut self, kind: Kind, wy: f32, th: &Theme) {
        match kind {
            Kind::Garbage => {
                // Heaps live at the kerb and spill into the outer lane.
                let side = if self.rng.chance(0.5) { 0 } else { LANES as i32 - 1 };
                if !self.lane_blocked(side, wy) {
                    let x = if side == 0 { ROAD_X + 42.0 } else { ROAD_X + ROAD_W - 42.0 } + self.rng.gauss() * 6.0;
                    let e = self.entity(Kind::Garbage, vec2(x, wy), Behaviour::Garbage, th);
                    self.items.push(e);
                }
            }
            Kind::Cow => {
                if let Some(lane) = self.free_lane(wy) {
                    let side = self.rng.chance(0.5);
                    let x = if side { ROAD_X + ROAD_W + 26.0 } else { ROAD_X - 26.0 };
                    let mut e = self.entity(Kind::Cow, vec2(x, wy), Behaviour::Cow(CowState::Crossing), th);
                    e.dir = if side { -1.0 } else { 1.0 };
                    e.stop_x = lane_x(lane) + self.rng.gauss() * 20.0;
                    if self.rng.chance(0.15) {
                        e.pos.x = e.stop_x;
                        e.behaviour = Behaviour::Cow(CowState::Standing(60.0));
                    }
                    self.items.push(e);
                }
            }
            Kind::Ped => {
                let side = self.rng.chance(0.5);
                let n = self.rng.range_i(2, 5);
                let base_x = if side { ROAD_X + ROAD_W + 16.0 } else { ROAD_X - 16.0 };
                for i in 0..n {
                    let x = base_x + if side { 1.0 } else { -1.0 } * i as f32 * 9.0 + self.rng.gauss() * 4.0;
                    let y = wy + self.rng.gauss() * 16.0;
                    let wait = self.rng.range(2.5, 6.0);
                    let mut e = self.entity(Kind::Ped, vec2(x, y), Behaviour::Ped(PedState::Waiting(wait)), th);
                    e.dir = if side { -1.0 } else { 1.0 };
                    e.stop_x = if side { ROAD_X - 50.0 } else { ROAD_X + ROAD_W + 50.0 };
                    e.vel = vec2(e.dir * self.rng.range(42.0, 72.0), 0.0);
                    self.items.push(e);
                }
            }
            Kind::Zebra => {
                // A herd trots across together, strung out along the road, each
                // one checking its stride somewhere on the tarmac before going on.
                let side = self.rng.chance(0.5);
                let n = self.rng.range_i(3, 5);
                let base_x = if side { ROAD_X + ROAD_W + 40.0 } else { ROAD_X - 40.0 };
                for i in 0..n {
                    let x = base_x + if side { 1.0 } else { -1.0 } * i as f32 * 22.0 + self.rng.gauss() * 8.0;
                    let y = wy + i as f32 * 34.0 + self.rng.gauss() * 18.0;
                    let mut e = self.entity(Kind::Zebra, vec2(x, y), Behaviour::Cow(CowState::Crossing), th);
                    e.dir = if side { -1.0 } else { 1.0 };
                    e.stop_x = ROAD_X + self.rng.range(0.15, 0.85) * ROAD_W;
                    e.scale = self.rng.range(0.9, 1.1);
                    self.items.push(e);
                }
            }
            Kind::Rhino => {
                if let Some(lane) = self.free_lane(wy) {
                    let side = self.rng.chance(0.5);
                    let x = if side { ROAD_X + ROAD_W + 40.0 } else { ROAD_X - 40.0 };
                    let mut e = self.entity(Kind::Rhino, vec2(x, wy), Behaviour::Cow(CowState::Crossing), th);
                    e.dir = if side { -1.0 } else { 1.0 };
                    e.stop_x = lane_x(lane) + self.rng.gauss() * 14.0;
                    if self.rng.chance(0.35) {
                        e.pos.x = e.stop_x;
                        e.behaviour = Behaviour::Cow(CowState::Standing(90.0));
                    }
                    self.items.push(e);
                }
            }
            Kind::Tuk => {
                let lane = self.rng.range_i(0, LANES as i32 - 1);
                let speed = self.rng.range(42.0, 74.0);
                let x = lane_x(lane);
                let lt = self.rng.range(1.5, 4.0);
                let e = self.entity(Kind::Tuk, vec2(x, wy), Behaviour::Tuk { speed_kmh: speed, target_x: x, lane_timer: lt, horn: 0.0, hit_cd: 0.0 }, th);
                self.items.push(e);
            }
            Kind::Taxi => {
                let lane = self.rng.range_i(0, LANES as i32 - 1);
                let speed = self.rng.range(55.0, 85.0);
                let x = lane_x(lane);
                let plan_y = wy + self.rng.range(250.0, 900.0);
                let e = self.entity(Kind::Taxi, vec2(x, wy), Behaviour::Taxi { speed_kmh: speed, cruise: speed, target_x: x, state: TaxiState::Cruising, horn: 0.0, hit_cd: 0.0, plan_y }, th);
                self.items.push(e);
            }
            Kind::Bus => {
                let lane = self.rng.range_i(0, LANES as i32 - 1);
                let speed = self.rng.range(28.0, 42.0);
                let e = self.entity(Kind::Bus, vec2(lane_x(lane), wy), Behaviour::Bus { speed_kmh: speed, hit_cd: 0.0 }, th);
                self.items.push(e);
            }
            Kind::Pipe => {
                let side = self.rng.chance(0.5);
                let x = if side { ROAD_X + ROAD_W - 6.0 } else { ROAD_X + 6.0 };
                let mut e = self.entity(Kind::Pipe, vec2(x, wy), Behaviour::Pipe, th);
                e.dir = if side { -1.0 } else { 1.0 };
                self.items.push(e);
            }
            Kind::Barricade => {
                if let Some(lane) = self.free_lane(wy) {
                    let bx = lane_x(lane) + self.rng.gauss() * 10.0;
                    let e = self.entity(Kind::Barricade, vec2(bx, wy), Behaviour::Barricade, th);
                    self.items.push(e);
                }
            }
            Kind::Gunman => {
                let side = if self.rng.chance(0.5) { 0 } else { 1 };
                let x = crate::scenery::kerb_x(side) - crate::scenery::outward(side) * 10.0;
                let mut e = self.entity(Kind::Gunman, vec2(x, wy), Behaviour::Gunman { state: GunState::Waiting, timer: 0.0, burst: 0 }, th);
                e.dir = if side == 0 { 1.0 } else { -1.0 };
                e.shirt = Color::from_hex(0x2c2c2c);
                self.items.push(e);
            }
            Kind::Bullet => {}
            Kind::Scooter => {
                // A small pack: two or three riding close together in one lane at
                // much the same speed, so the group reads as one thing to dodge.
                let n = self.rng.range_i(2, 3);
                let lane = self.rng.range_i(0, LANES as i32 - 1);
                let base_speed = self.rng.range(60.0, 90.0);
                let lt = self.rng.range(1.5, 3.0);
                for i in 0..n {
                    let x = lane_x(lane) + (i as f32 - (n - 1) as f32 * 0.5) * 20.0 + self.rng.gauss() * 6.0;
                    let speed = base_speed + self.rng.gauss() * 3.0;
                    let sy = wy + i as f32 * 46.0 + self.rng.gauss() * 8.0;
                    let mut e = self.entity(Kind::Scooter, vec2(x, sy), Behaviour::Tuk { speed_kmh: speed, target_x: x, lane_timer: lt, horn: 0.0, hit_cd: 0.0 }, th);
                    e.variant = self.rng.range_i(0, 3) as usize;
                    self.items.push(e);
                }
            }
            Kind::Buffalo => {
                if let Some(lane) = self.free_lane(wy) {
                    let side = self.rng.chance(0.5);
                    let x = if side { ROAD_X + ROAD_W + 30.0 } else { ROAD_X - 30.0 };
                    let mut e = self.entity(Kind::Buffalo, vec2(x, wy), Behaviour::Cow(CowState::Crossing), th);
                    e.dir = if side { -1.0 } else { 1.0 };
                    e.stop_x = lane_x(lane) + self.rng.gauss() * 16.0;
                    if self.rng.chance(0.3) {
                        e.pos.x = e.stop_x;
                        e.behaviour = Behaviour::Cow(CowState::Standing(80.0));
                    }
                    self.items.push(e);
                }
            }
            Kind::Pothole => {
                if let Some(lane) = self.free_lane(wy) {
                    let px = lane_x(lane) + self.rng.gauss() * 30.0;
                    let e = self.entity(Kind::Pothole, vec2(px, wy), Behaviour::Pothole, th);
                    self.items.push(e);
                }
            }
            Kind::Jeepney => {
                let lane = self.rng.range_i(0, LANES as i32 - 1);
                let speed = self.rng.range(42.0, 62.0);
                let x = lane_x(lane);
                let smoker = self.rng.chance(0.4);
                let plan_y = if smoker { f32::MAX } else { wy + self.rng.range(300.0, 1100.0) };
                let e = self.entity(Kind::Jeepney, vec2(x, wy), Behaviour::Jeepney { speed_kmh: speed, cruise: speed, target_x: x, state: JeepState::Driving, smoker, plan_y, horn: 0.0, hit_cd: 0.0 }, th);
                self.items.push(e);
            }
            Kind::Tricycle => {
                let lane = self.rng.range_i(0, LANES as i32 - 1);
                let x = lane_x(lane) + self.rng.gauss() * 20.0;
                let speed = self.rng.range(34.0, 54.0);
                let lt = self.rng.range(3.0, 7.0);
                let e = self.entity(Kind::Tricycle, vec2(x, wy), Behaviour::Tuk { speed_kmh: speed, target_x: x, lane_timer: lt, horn: 0.0, hit_cd: 0.0 }, th);
                self.items.push(e);
            }
            Kind::Leak => {
                let side = self.rng.chance(0.5);
                let x = if side { ROAD_X + ROAD_W - 6.0 } else { ROAD_X + 6.0 };
                let mut e = self.entity(Kind::Leak, vec2(x, wy), Behaviour::Pipe, th);
                e.dir = if side { -1.0 } else { 1.0 };
                self.items.push(e);
            }
            Kind::Flood => {
                let len = self.rng.range(220.0, 420.0);
                let e = self.entity(Kind::Flood, vec2(ROAD_X + ROAD_W / 2.0, wy + len / 2.0), Behaviour::Flood { len }, th);
                self.items.push(e);
            }
            Kind::Croc => {
                if let Some(lane) = self.free_lane(wy) {
                    let side = self.rng.chance(0.5);
                    let x = if side { ROAD_X + ROAD_W + 40.0 } else { ROAD_X - 40.0 };
                    let mut e = self.entity(Kind::Croc, vec2(x, wy), Behaviour::Cow(CowState::Crossing), th);
                    e.dir = if side { -1.0 } else { 1.0 };
                    e.stop_x = lane_x(lane) + self.rng.gauss() * 20.0;
                    if self.rng.chance(0.4) {
                        e.pos.x = e.stop_x;
                        e.behaviour = Behaviour::Cow(CowState::Standing(90.0));
                    }
                    self.items.push(e);
                }
            }
            Kind::Snake => {
                let side = self.rng.chance(0.5);
                let x = if side { ROAD_X + ROAD_W + 20.0 } else { ROAD_X - 20.0 };
                let wait = self.rng.range(1.0, 4.0);
                let mut e = self.entity(Kind::Snake, vec2(x, wy), Behaviour::Ped(PedState::Waiting(wait)), th);
                e.dir = if side { -1.0 } else { 1.0 };
                e.stop_x = if side { ROAD_X - 60.0 } else { ROAD_X + ROAD_W + 60.0 };
                e.vel = vec2(e.dir * self.rng.range(150.0, 240.0), 0.0);
                self.items.push(e);
            }
            Kind::LumberTruck => {
                let lane = self.rng.range_i(0, LANES as i32 - 1);
                let speed = self.rng.range(30.0, 44.0);
                let nd = wy + self.rng.range(400.0, 900.0);
                let logs = self.rng.range_i(1, 2);
                let e = self.entity(Kind::LumberTruck, vec2(lane_x(lane), wy), Behaviour::Truck { speed_kmh: speed, next_drop: nd, logs }, th);
                self.items.push(e);
            }
            Kind::Log => {}
            Kind::Ice => {
                if let Some(lane) = self.free_lane(wy) {
                    // Mostly a patch in one lane; now and then a sheet across two.
                    let wide = self.rng.chance(0.3);
                    let x = if wide { lane_x(lane).clamp(ROAD_X + LANE_W, ROAD_X + ROAD_W - LANE_W) + self.rng.gauss() * 20.0 } else { lane_x(lane) + self.rng.gauss() * 24.0 };
                    let mut e = self.entity(Kind::Ice, vec2(x, wy), Behaviour::Ice, th);
                    e.scale = if wide { self.rng.range(1.6, 2.0) } else { self.rng.range(0.85, 1.25) };
                    self.items.push(e);
                }
            }
            Kind::IceSheet => {
                // One lane glazed for a short stretch, cambered one way or the other.
                let lane = self.rng.range_i(0, LANES as i32 - 1);
                let len = self.rng.range(140.0, 240.0);
                let drift = if self.rng.chance(0.5) { 1.0 } else { -1.0 } * self.rng.range(0.6, 1.0);
                let e = self.entity(Kind::IceSheet, vec2(lane_x(lane), wy + len / 2.0), Behaviour::IceSheet { len, drift }, th);
                self.items.push(e);
            }
            Kind::Rock => {
                let n = if self.rng.chance(0.3) { 2 } else { 1 };
                // Rocks come off the mountain, not up out of the valley.
                let side = crate::scenery::uphill_side(wy);
                for i in 0..n {
                    let x = if side == 0 { LEFT_LIMIT - 26.0 } else { RIGHT_LIMIT + 26.0 };
                    let y = wy + i as f32 * 90.0 + self.rng.gauss() * 20.0;
                    let mut e = self.entity(Kind::Rock, vec2(x, y), Behaviour::Rock { state: RockState::Waiting, vx: 0.0, cd: 0.0 }, th);
                    e.dir = if side == 0 { 1.0 } else { -1.0 };
                    e.scale = self.rng.range(0.8, 1.25);
                    e.variant = self.rng.range_i(0, 1) as usize;
                    // Where it comes to rest: somewhere on the road, or clean across it.
                    let reach = if self.rng.chance(0.25) { ROAD_W + 80.0 } else { self.rng.range(0.25, 0.9) * ROAD_W };
                    e.stop_x = if side == 0 { ROAD_X + reach } else { ROAD_X + ROAD_W - reach };
                    self.items.push(e);
                }
            }
            Kind::Goat => {
                // A small herd skipping across in a line.
                let side = self.rng.chance(0.5);
                let n = self.rng.range_i(2, 4);
                let base_x = if side { ROAD_X + ROAD_W + 30.0 } else { ROAD_X - 30.0 };
                for i in 0..n {
                    let x = base_x + if side { 1.0 } else { -1.0 } * i as f32 * 16.0 + self.rng.gauss() * 6.0;
                    let y = wy + i as f32 * 26.0 + self.rng.gauss() * 10.0;
                    let mut e = self.entity(Kind::Goat, vec2(x, y), Behaviour::Cow(CowState::Crossing), th);
                    e.dir = if side { -1.0 } else { 1.0 };
                    e.stop_x = ROAD_X + self.rng.range(0.15, 0.85) * ROAD_W;
                    e.scale = self.rng.range(0.85, 1.1);
                    self.items.push(e);
                }
            }
            Kind::Bear => {
                if let Some(lane) = self.free_lane(wy) {
                    let side = self.rng.chance(0.5);
                    let x = if side { ROAD_X + ROAD_W + 36.0 } else { ROAD_X - 36.0 };
                    let mut e = self.entity(Kind::Bear, vec2(x, wy), Behaviour::Cow(CowState::Crossing), th);
                    e.dir = if side { -1.0 } else { 1.0 };
                    e.stop_x = lane_x(lane) + self.rng.gauss() * 14.0;
                    if self.rng.chance(0.4) {
                        e.pos.x = e.stop_x;
                        e.behaviour = Behaviour::Cow(CowState::Standing(self.rng.range(6.0, 12.0)));
                    }
                    self.items.push(e);
                }
            }
            Kind::Tourist => {
                let lane = self.rng.range_i(0, LANES as i32 - 1);
                let x = lane_x(lane) + self.rng.gauss() * 10.0;
                let speed = self.rng.range(32.0, 48.0);
                let lt = self.rng.range(6.0, 12.0);
                let e = self.entity(Kind::Tourist, vec2(x, wy), Behaviour::Tuk { speed_kmh: speed, target_x: x, lane_timer: lt, horn: 0.0, hit_cd: 0.0 }, th);
                self.items.push(e);
            }
            Kind::Plough => {
                let lane = if self.rng.chance(0.5) { 0 } else { LANES as i32 - 1 };
                let speed = self.rng.range(22.0, 30.0);
                let e = self.entity(Kind::Plough, vec2(lane_x(lane), wy), Behaviour::Bus { speed_kmh: speed, hit_cd: 0.0 }, th);
                self.items.push(e);
            }
            Kind::Wire => {
                let side = if self.rng.chance(0.5) { 0 } else { 1 };
                let px = crate::scenery::pole_x(side);
                let reach = self.rng.range(0.45, 0.8) * ROAD_W;
                let land_x = if side == 0 { ROAD_X + reach } else { ROAD_X + ROAD_W - reach };
                let land = vec2(land_x, wy + self.rng.range(-30.0, 30.0));
                let mut e = self.entity(Kind::Wire, vec2(px, wy), Behaviour::Wire { state: WireState::Hanging, land, hit_cd: 0.0 }, th);
                e.dir = if side == 0 { 1.0 } else { -1.0 };
                self.items.push(e);
            }
        }
    }

    /// Something pulls out of a side road into the traffic as the car approaches.
    /// `junctions` are (chunk index, side, world y) for visible side roads.
    pub fn junction_traffic(&mut self, junctions: &[(i64, usize, f32)], car_y: f32, th: &Theme, events: &mut Vec<HitEvent>) {
        for &(idx, side, wy) in junctions {
            let ahead = wy - car_y;
            if ahead < 220.0 || ahead > 760.0 || self.used_junctions.contains(&idx) {
                continue;
            }
            self.used_junctions.insert(idx);
            let order = [Kind::Taxi, Kind::Jeepney, Kind::Tuk, Kind::Tricycle, Kind::Tourist, Kind::Scooter, Kind::LumberTruck];
            let Some(kind) = order.iter().copied().find(|k| th.spawns.iter().any(|(sk, _, _)| sk == k)) else { continue };
            let lane = if side == 0 { 0 } else { LANES as i32 - 1 };
            let target = lane_x(lane);
            let x = if side == 0 { LEFT_LIMIT - 70.0 } else { RIGHT_LIMIT + 70.0 };
            let pos = vec2(x, wy + 10.0);
            let mut e = match kind {
                Kind::Taxi => {
                    let sp = self.rng.range(55.0, 80.0);
                    let plan_y = wy + self.rng.range(900.0, 1800.0);
                    self.entity(Kind::Taxi, pos, Behaviour::Taxi { speed_kmh: 0.0, cruise: sp, target_x: target, state: TaxiState::Cruising, horn: 0.8, hit_cd: 0.0, plan_y }, th)
                }
                Kind::Jeepney => {
                    let sp = self.rng.range(42.0, 60.0);
                    let smoker = self.rng.chance(0.3);
                    let plan_y = wy + self.rng.range(900.0, 2000.0);
                    self.entity(Kind::Jeepney, pos, Behaviour::Jeepney { speed_kmh: 0.0, cruise: sp, target_x: target, state: JeepState::Driving, smoker, plan_y, horn: 0.8, hit_cd: 0.0 }, th)
                }
                Kind::LumberTruck => {
                    let sp = self.rng.range(28.0, 40.0);
                    let logs = self.rng.range_i(2, 3);
                    let next_drop = wy + self.rng.range(400.0, 900.0);
                    let mut t = self.entity(Kind::LumberTruck, vec2(target, wy + 10.0), Behaviour::Truck { speed_kmh: sp, next_drop, logs }, th);
                    t.vel = Vec2::ZERO;
                    t
                }
                k => {
                    let sp = match k { Kind::Scooter => self.rng.range(60.0, 90.0), Kind::Tricycle => self.rng.range(34.0, 52.0), Kind::Tourist => self.rng.range(30.0, 44.0), _ => self.rng.range(42.0, 70.0) };
                    let lt = self.rng.range(1.5, 4.0);
                    let mut t = self.entity(k, pos, Behaviour::Tuk { speed_kmh: sp, target_x: target, lane_timer: lt, horn: 0.8, hit_cd: 0.0 }, th);
                    if k == Kind::Scooter {
                        t.variant = self.rng.range_i(0, 3) as usize;
                    }
                    t
                }
            };
            e.passed = true;
            e.rot = if side == 0 { 0.5 } else { -0.5 };
            events.push(HitEvent { kind, pos: e.pos, label: "HORN", score: 0, shake: 0.0 });
            self.items.push(e);
        }
    }

    fn entity(&mut self, kind: Kind, pos: Vec2, behaviour: Behaviour, th: &Theme) -> Entity {
        Entity {
            kind,
            pos,
            vel: Vec2::ZERO,
            dir: 1.0,
            stop_x: pos.x,
            behaviour,
            variant: self.rng.range_i(0, 2) as usize,
            phase: self.rng.range(0.0, 6.28),
            hit: false,
            passed: false,
            shirt: *self.rng.pick(&th.cloth),
            skin: *self.rng.pick(&th.skin),
            scale: self.rng.range(0.9, 1.05),
            rot: 0.0,
            fire: 0.0,
            flung: None,
            wrecked: false,
            seen: false,
            boarding: false,
            panic: 1.0,
            dead: false,
            plan_follow: None,
        }
    }

    pub fn update(&mut self, dt: f32, car: &mut Car, particles: &mut Particles, th: &Theme, fx: &WeaponFx, events: &mut Vec<HitEvent>) {
        let dist_m = car.distance_m();
        let d = difficulty(dist_m);

        // --- director -----------------------------------------------------
        let ahead = car.y + VH * 0.85 + 140.0;
        let finish_y = LEVEL_LENGTH_M * PX_PER_M;
        while self.next_spawn_y < ahead {
            let wy = self.next_spawn_y;
            if wy < finish_y - 200.0 {
                self.spawn(wy, d, th);
            }
            self.next_spawn_y += lerp(430.0, 185.0, d) * self.rng.range(0.7, 1.35);
        }
        if th.ice_every_m > 0.0 {
            while self.next_ice_y < ahead {
                let wy = self.next_ice_y;
                if wy < finish_y - 300.0 {
                    self.spawn_kind(Kind::IceSheet, wy, th);
                }
                self.next_ice_y += th.ice_every_m * PX_PER_M * self.rng.range(0.5, 1.6);
            }
        }
        self.tuk_behind_timer -= dt;
        if self.tuk_behind_timer <= 0.0 {
            self.tuk_behind_timer = self.rng.range(5.0, 10.0);
            if car.speed < 50.0 && car.y > 300.0 {
                let lane = self.rng.range_i(0, LANES as i32 - 1);
                let x = lane_x(lane);
                let has_tuk = th.spawns.iter().any(|(k, _, _)| *k == Kind::Tuk);
                let has_scooter = th.spawns.iter().any(|(k, _, _)| *k == Kind::Scooter);
                let has_tourist = th.spawns.iter().any(|(k, _, _)| *k == Kind::Tourist);
                let sp = self.rng.range(50.0, 70.0);
                let e = if has_scooter {
                    let mut s = self.entity(Kind::Scooter, vec2(x, car.y - 520.0), Behaviour::Tuk { speed_kmh: sp + 20.0, target_x: x, lane_timer: 1.5, horn: 0.0, hit_cd: 0.0 }, th);
                    s.variant = self.rng.range_i(0, 3) as usize;
                    s
                } else if has_tuk {
                    self.entity(Kind::Tuk, vec2(x, car.y - 520.0), Behaviour::Tuk { speed_kmh: sp, target_x: x, lane_timer: 3.0, horn: 0.0, hit_cd: 0.0 }, th)
                } else if has_tourist {
                    self.entity(Kind::Tourist, vec2(x, car.y - 520.0), Behaviour::Tuk { speed_kmh: sp - 12.0, target_x: x, lane_timer: 8.0, horn: 0.0, hit_cd: 0.0 }, th)
                } else {
                    self.entity(Kind::Taxi, vec2(x, car.y - 520.0), Behaviour::Taxi { speed_kmh: sp + 10.0, cruise: sp + 10.0, target_x: x, state: TaxiState::Cruising, horn: 0.0, hit_cd: 0.0, plan_y: car.y + 600.0 }, th)
                };
                self.items.push(e);
            }
        }

        // --- behaviour ------------------------------------------------------
        let car_speed_px = car.speed * PX_PER_KMH;
        let car_pos = vec2(car.x, car.y);
        let others: Vec<(Vec2, Kind, bool)> = self.items.iter().map(|e| (e.pos, e.kind, e.wrecked)).collect();
        let mut spawned: Vec<Entity> = Vec::new();
        for (i, e) in self.items.iter_mut().enumerate() {
            e.phase += dt * 6.0;
            if matches!(e.kind, Kind::Cow | Kind::Buffalo | Kind::Rhino | Kind::Bear) {
                let on_screen = e.pos.y - car_pos.y < VH * 0.85 && e.pos.y > car_pos.y - 200.0;
                if on_screen && (!e.seen || self.rng.chance(0.0012)) {
                    e.seen = true;
                    events.push(HitEvent { kind: e.kind, pos: e.pos, label: "MOO", score: 0, shake: 0.0 });
                }
            }
            // Anything the shield threw.
            if let Some(f) = &mut e.flung {
                let done = f.update(&mut e.pos, dt);
                e.rot = f.rot;
                let (lo, hi) = (LEFT_LIMIT + 30.0, RIGHT_LIMIT - 30.0);
                let stopped = e.pos.x <= lo || e.pos.x >= hi;
                e.pos.x = e.pos.x.clamp(lo, hi);
                if done || stopped {
                    e.flung = None;
                    e.wrecked = true;
                    e.vel = Vec2::ZERO;
                    if matches!(e.kind, Kind::Tuk | Kind::Taxi) {
                        dust(particles, e.pos, &mut self.rng, 12);
                    }
                }
                continue;
            }
            match &mut e.behaviour {
                Behaviour::Garbage | Behaviour::Barricade | Behaviour::Ice | Behaviour::IceSheet { .. } => {}
                Behaviour::Pipe => {
                    // Geyser from the kerb, only while on screen (leaks just seep).
                    if e.kind == Kind::Pipe && (e.pos.y - car_pos.y).abs() < VH && self.rng.chance(0.5) {
                        particles.spawn(Particle {
                            pos: e.pos + vec2(e.dir * 2.0, 0.0),
                            vel: vec2(e.dir * self.rng.range(120.0, 260.0), self.rng.gauss() * 70.0),
                            life: self.rng.range(0.5, 0.9),
                            max_life: 0.9,
                            size0: 3.0,
                            size1: 7.0,
                            c0: Color::new(0.75, 0.85, 0.95, 0.85),
                            c1: Color::new(0.6, 0.7, 0.85, 0.0),
                            drag: 1.8,
                        additive: false,
                        });
                    }
                }
                Behaviour::Cow(state) => match state {
                    CowState::Crossing => {
                        let sp = match e.kind { Kind::Buffalo => 17.0, Kind::Croc => 14.0, Kind::Rhino => 11.0, Kind::Zebra => 64.0, Kind::Goat => 46.0, Kind::Bear => 9.0, _ => 24.0 } + (e.phase * 0.5).sin() * 4.0;
                        e.pos.x += e.dir * sp * dt;
                        e.vel = vec2(e.dir * sp, 0.0);
                        if (e.pos.x - e.stop_x) * e.dir >= 0.0 {
                            let stand = match e.kind { Kind::Zebra => self.rng.range(0.3, 1.4), Kind::Goat => self.rng.range(0.4, 1.6), Kind::Rhino => self.rng.range(6.0, 14.0), Kind::Bear => self.rng.range(5.0, 11.0), _ => self.rng.range(2.0, 7.0) };
                            *state = CowState::Standing(stand);
                            e.vel = Vec2::ZERO;
                        }
                    }
                    CowState::Standing(t) => {
                        *t -= dt;
                        if *t <= 0.0 {
                            e.stop_x = if e.dir > 0.0 { ROAD_X + ROAD_W + 60.0 } else { ROAD_X - 60.0 };
                            *state = CowState::Crossing;
                        }
                    }
                    CowState::Fleeing => {
                        e.pos += e.vel * dt;
                        e.vel.y *= 1.0 - (1.5 * dt).min(1.0);
                    }
                },
                Behaviour::Ped(state) => {
                    match state {
                        PedState::Waiting(t) => {
                            *t -= dt;
                            let trigger = (car_speed_px * 2.0).max(340.0);
                            let ahead_of_car = e.pos.y - car_pos.y;
                            if *t <= 0.0 || (ahead_of_car > 0.0 && ahead_of_car < trigger) {
                                *state = PedState::Crossing;
                            }
                        }
                        PedState::Crossing => {
                            e.pos.x += e.vel.x * e.panic * dt;
                            if e.boarding && (e.pos.x - e.stop_x).abs() < 8.0 {
                                e.dead = true;
                            }
                            let on_road = e.pos.x > ROAD_X && e.pos.x < ROAD_X + ROAD_W;
                            let car_near = (e.pos.y - car_pos.y) > 0.0 && (e.pos.y - car_pos.y) < 260.0;
                            if on_road && e.panic <= 1.0 && !e.boarding && car_near && self.rng.chance(0.004) {
                                *state = PedState::Pausing(self.rng.range(0.35, 0.9));
                            }
                        }
                        PedState::Pausing(t) => {
                            *t -= dt;
                            if *t <= 0.0 {
                                *state = PedState::Crossing;
                            }
                        }
                        PedState::Flung(f) => {
                            if f.update(&mut e.pos, dt) {
                                *state = PedState::Dazed(2.5);
                            }
                            e.pos.x = e.pos.x.clamp(LEFT_LIMIT + 8.0, RIGHT_LIMIT - 8.0);
                        }
                        PedState::Dazed(t) => {
                            *t -= dt;
                            if *t <= 0.0 {
                                e.vel.x = e.dir * 80.0;
                                *state = PedState::Crossing;
                            }
                        }
                    }
                }
                Behaviour::Tuk { speed_kmh, target_x, lane_timer, horn, hit_cd } => {
                    *horn = (*horn - dt).max(0.0);
                    *hit_cd = (*hit_cd - dt).max(0.0);
                    if e.wrecked {
                        continue;
                    }
                    if e.fire > 0.0 {
                        coast_to_kerb(&mut e.pos, &mut e.vel, &mut e.rot, &mut e.wrecked, speed_kmh, target_x, dt);
                        continue;
                    }
                    *lane_timer -= dt;
                    let mut desired = *speed_kmh;
                    for (j, (op, ok, ow)) in others.iter().enumerate() {
                        if j == i || matches!(ok, Kind::Ice | Kind::IceSheet) {
                            continue;
                        }
                        let dy = op.y - e.pos.y;
                        if dy > 0.0 && dy < 130.0 && (op.x - e.pos.x).abs() < 40.0 {
                            desired = match ok {
                                Kind::Tuk | Kind::Taxi | Kind::Bus | Kind::Tourist | Kind::Plough if !ow => desired.min(*speed_kmh * 0.9),
                                _ => 12.0,
                            };
                            if *horn <= 0.0 && self.rng.chance(0.02) {
                                *horn = 0.5;
                                events.push(HitEvent { kind: Kind::Tuk, pos: e.pos, label: "HORN", score: 0, shake: 0.0 });
                            }
                        }
                    }
                    let scooter = e.kind == Kind::Scooter;
                    let tourist = e.kind == Kind::Tourist;
                    if *lane_timer <= 0.0 {
                        *lane_timer = if scooter { self.rng.range(1.2, 3.0) } else if tourist { self.rng.range(6.0, 12.0) } else { self.rng.range(2.0, 5.5) };
                        if self.rng.chance(if scooter { 0.5 } else if tourist { 0.3 } else { 0.4 }) {
                            let cur = ((e.pos.x - ROAD_X) / LANE_W).floor() as i32;
                            let nl = (cur + if self.rng.chance(0.5) { 1 } else { -1 }).clamp(0, LANES as i32 - 1);
                            *target_x = lane_x(nl) + self.rng.gauss() * if scooter { 24.0 } else { 12.0 };
                            if self.rng.chance(0.5) {
                                *horn = 0.6;
                                events.push(HitEvent { kind: Kind::Tuk, pos: e.pos, label: "HORN", score: 0, shake: 0.0 });
                            }
                        }
                    }
                    let lat = if scooter { 220.0 } else { 140.0 };
                    drive_toward(&mut e.pos, &mut e.vel, &mut e.rot, desired, *target_x, if scooter { 70.0 } else { 40.0 }, lat, dt);
                }
                Behaviour::Pothole => {}
                Behaviour::Flood { .. } => {}
                Behaviour::Jeepney { speed_kmh, cruise, target_x, state, smoker, plan_y, horn, hit_cd } => {
                    *horn = (*horn - dt).max(0.0);
                    *hit_cd = (*hit_cd - dt).max(0.0);
                    if e.wrecked {
                        continue;
                    }
                    if e.fire > 0.0 {
                        coast_to_kerb(&mut e.pos, &mut e.vel, &mut e.rot, &mut e.wrecked, speed_kmh, target_x, dt);
                        continue;
                    }
                    let mut desired = *cruise;
                    for (j, (op, ok, ow)) in others.iter().enumerate() {
                        if j != i && op.y - e.pos.y > 0.0 && op.y - e.pos.y < 170.0 && (op.x - e.pos.x).abs() < 46.0 {
                            desired = match ok {
                                Kind::Tuk | Kind::Taxi | Kind::Bus | Kind::Jeepney | Kind::Tricycle | Kind::Scooter if !ow => desired.min(*cruise * 0.85),
                                _ => 8.0,
                            };
                        }
                    }
                    if *smoker && (e.pos.y - car_pos.y).abs() < VH && self.rng.chance(0.9) {
                        // Thick black exhaust pouring out of the back.
                        particles.spawn(Particle {
                            pos: e.pos + vec2(self.rng.gauss() * 6.0 + 12.0, -JEEP_H * 0.5),
                            vel: vec2(self.rng.gauss() * 30.0, -self.rng.range(60.0, 140.0)),
                            life: self.rng.range(1.2, 2.4),
                            max_life: 2.4,
                            size0: 10.0,
                            size1: 54.0,
                            c0: Color::new(0.08, 0.08, 0.08, 0.75),
                            c1: Color::new(0.1, 0.1, 0.1, 0.0),
                            drag: 0.6,
                        additive: false,
                        });
                    }
                    match state {
                        JeepState::Driving => {
                            if e.pos.y > *plan_y {
                                *state = JeepState::Stalling;
                                *horn = 0.5;
                                events.push(HitEvent { kind: Kind::Jeepney, pos: e.pos, label: "HORN", score: 0, shake: 0.0 });
                                for _ in 0..12 {
                                    particles.spawn(Particle { pos: e.pos + vec2(self.rng.gauss() * 10.0, JEEP_H * 0.4), vel: vec2(self.rng.gauss() * 40.0, self.rng.range(20.0, 80.0)), life: 1.5, max_life: 1.5, size0: 8.0, size1: 40.0, c0: Color::new(0.1, 0.1, 0.1, 0.7), c1: Color::new(0.1, 0.1, 0.1, 0.0), drag: 0.8, additive: false });
                                }
                            }
                            drive_toward(&mut e.pos, &mut e.vel, &mut e.rot, desired, *target_x, 30.0, 120.0, dt);
                        }
                        JeepState::Stalling => {
                            drive_toward(&mut e.pos, &mut e.vel, &mut e.rot, 0.0, *target_x, 60.0, 120.0, dt);
                            if e.vel.y.abs() < 3.0 {
                                e.vel = Vec2::ZERO;
                                *state = JeepState::Stalled(self.rng.range(2.0, 3.5));
                                // Passengers pile out the back to push.
                                let n = self.rng.range_i(2, 4);
                                for k in 0..n {
                                    let mut p = make_person(&mut self.rng, e.pos + vec2(-16.0 + k as f32 * 11.0, -JEEP_H * 0.5 - 14.0), 1.0, th);
                                    p.vel = Vec2::ZERO;
                                    p.behaviour = Behaviour::Ped(PedState::Pausing(60.0));
                                    p.boarding = true;
                                    p.stop_x = -9999.0;
                                    p.plan_follow = Some(i);
                                    spawned.push(p);
                                }
                            }
                        }
                        JeepState::Stalled(t) => {
                            *t -= dt;
                            if *t <= 0.0 {
                                let side = if e.pos.x > ROAD_X + ROAD_W / 2.0 { 1.0 } else { -1.0 };
                                *target_x = if side > 0.0 { ROAD_X + ROAD_W - 26.0 } else { ROAD_X + 26.0 };
                                *state = JeepState::Pushing;
                            }
                        }
                        JeepState::Pushing => {
                            drive_toward(&mut e.pos, &mut e.vel, &mut e.rot, 7.0, *target_x, 20.0, 60.0, dt);
                            if (e.pos.x - *target_x).abs() < 5.0 {
                                e.wrecked = true;
                                e.vel = Vec2::ZERO;
                            }
                        }
                    }
                    *speed_kmh = e.vel.y / PX_PER_KMH;
                }
                Behaviour::Truck { speed_kmh, next_drop, logs } => {
                    if e.wrecked {
                        continue;
                    }
                    if e.fire > 0.0 {
                        let mut target = e.pos.x;
                        coast_to_kerb(&mut e.pos, &mut e.vel, &mut e.rot, &mut e.wrecked, speed_kmh, &mut target, dt);
                        continue;
                    }
                    let mut desired = *speed_kmh;
                    for (j, (op, _, _)) in others.iter().enumerate() {
                        if j != i && op.y - e.pos.y > 0.0 && op.y - e.pos.y < 200.0 && (op.x - e.pos.x).abs() < 50.0 {
                            desired = 6.0;
                        }
                    }
                    let v = e.vel.y / PX_PER_KMH;
                    e.vel.y = approach(v, desired, 20.0 * dt) * PX_PER_KMH;
                    e.pos.y += e.vel.y * dt;
                    e.rot = (e.phase * 0.3).sin() * 0.02;
                    if *logs > 0 && e.pos.y > *next_drop && (e.pos.y - car_pos.y) < VH * 1.1 {
                        *logs -= 1;
                        *next_drop = e.pos.y + self.rng.range(900.0, 1800.0);
                        let mut l = Entity { kind: Kind::Log, pos: e.pos + vec2(self.rng.gauss() * 10.0, -TRUCK_H * 0.5 - 20.0), vel: vec2(0.0, e.vel.y * 0.5), dir: 0.0, stop_x: 0.0, behaviour: Behaviour::Log { vy: e.vel.y * 0.5 }, variant: 0, phase: 0.0, hit: false, passed: true, shirt: WHITE, skin: WHITE, scale: 1.0, rot: self.rng.gauss() * 0.08, fire: 0.0, flung: None, wrecked: false, seen: true, boarding: false, panic: 1.0, dead: false, plan_follow: None };
                        l.phase = 0.0;
                        let lp = l.pos;
                        spawned.push(l);
                        events.push(HitEvent { kind: Kind::Log, pos: lp, label: "LOG LOOSE!", score: 0, shake: 2.0 });
                        dust(particles, lp, &mut self.rng, 8);
                    }
                }
                Behaviour::Log { vy } => {
                    // Rolls backward relative to the truck, bleeding speed; faster to stop on dirt.
                    let decel = match crate::surface::at(e.pos.y) { crate::surface::Surface::Dirt => 220.0, crate::surface::Surface::Flood => 320.0, _ => 90.0 };
                    *vy = approach(*vy, -160.0, decel * dt);
                    // It comes to rest when its backward roll has died down to a crawl.
                    if *vy < 0.0 && *vy > -8.0 {
                        *vy = 0.0;
                    }
                    e.vel.y = *vy;
                    e.pos.y += *vy * dt;
                    e.phase += *vy * dt * 0.08;
                    if *vy != 0.0 && (e.pos.y - car_pos.y).abs() < VH && self.rng.chance(0.3) {
                        dust(particles, e.pos + vec2(self.rng.gauss() * 40.0, 0.0), &mut self.rng, 1);
                    }
                }
                Behaviour::Rock { state, vx, cd } => {
                    *cd = (*cd - dt).max(0.0);
                    let dy = e.pos.y - car_pos.y;
                    match state {
                        RockState::Waiting => {
                            // Pebbles trickle down the slope before it goes.
                            if dy > 0.0 && dy < 760.0 && self.rng.chance(0.12) {
                                particles.spawn(Particle { pos: e.pos + vec2(self.rng.gauss() * 10.0, self.rng.gauss() * 8.0), vel: vec2(e.dir * self.rng.range(40.0, 90.0), self.rng.gauss() * 20.0), life: 0.5, max_life: 0.5, size0: 2.0, size1: 1.0, c0: Color::new(0.45, 0.43, 0.42, 1.0), c1: Color::new(0.45, 0.43, 0.42, 0.0), drag: 1.5, additive: false });
                            }
                            if dy > 0.0 && dy < (car_speed_px * 1.5).max(420.0) {
                                *state = RockState::Rolling;
                                *vx = e.dir * self.rng.range(300.0, 420.0);
                                events.push(HitEvent { kind: Kind::Rock, pos: e.pos, label: "ROCKFALL!", score: 0, shake: 4.0 });
                            }
                        }
                        RockState::Rolling => {
                            e.pos.x += *vx * dt;
                            *vx -= e.dir * 140.0 * dt;
                            e.rot += *vx * dt / 22.0;
                            e.vel = vec2(*vx, 0.0);
                            if (e.pos.x - e.stop_x) * e.dir >= 0.0 || *vx * e.dir <= 20.0 {
                                *state = RockState::Resting;
                                *vx = 0.0;
                                e.vel = Vec2::ZERO;
                                dust(particles, e.pos, &mut self.rng, 8);
                            } else if dy.abs() < VH && self.rng.chance(0.5) {
                                dust(particles, e.pos + vec2(-e.dir * 10.0, 0.0), &mut self.rng, 1);
                            }
                        }
                        RockState::Resting => {}
                    }
                }
                Behaviour::Wire { state, land, hit_cd } => {
                    *hit_cd = (*hit_cd - dt).max(0.0);
                    let dy = e.pos.y - car_pos.y;
                    match state {
                        WireState::Hanging => {
                            // Sparks at the pole top warn you before it goes.
                            if dy > 0.0 && dy < 760.0 && self.rng.chance(0.15) {
                                particles.spawn(Particle { pos: e.pos + vec2(self.rng.gauss() * 3.0, self.rng.gauss() * 3.0), vel: vec2(self.rng.gauss() * 60.0, self.rng.gauss() * 60.0), life: 0.25, max_life: 0.25, size0: 2.5, size1: 0.5, c0: Color::new(0.7, 0.9, 1.0, 1.0), c1: Color::new(0.3, 0.6, 1.0, 0.0), drag: 2.0, additive: false });
                            }
                            if dy > 0.0 && dy < (car_speed_px * 1.4).max(380.0) {
                                *state = WireState::Falling(0.0);
                                events.push(HitEvent { kind: Kind::Wire, pos: e.pos, label: "SNAP", score: 0, shake: 0.0 });
                            }
                        }
                        WireState::Falling(t) => {
                            *t += dt / 0.55;
                            if *t >= 1.0 {
                                *state = WireState::Down;
                            }
                        }
                        WireState::Down => {}
                    }
                    // A live wire on the ground spits sparks.
                    if !matches!(state, WireState::Hanging) && dy.abs() < VH && self.rng.chance(0.3) {
                        let t = match state { WireState::Falling(t) => *t, _ => 1.0 };
                        let end = e.pos + (*land - e.pos) * t;
                        let p = e.pos + (end - e.pos) * self.rng.range(0.0, 1.0);
                        particles.spawn(Particle { pos: p, vel: vec2(self.rng.gauss() * 80.0, self.rng.gauss() * 80.0), life: 0.2, max_life: 0.2, size0: 3.0, size1: 0.5, c0: Color::new(0.8, 0.95, 1.0, 1.0), c1: Color::new(0.3, 0.6, 1.0, 0.0), drag: 2.0, additive: false });
                    }
                }
                Behaviour::Taxi { speed_kmh, cruise, target_x, state, horn, hit_cd, plan_y } => {
                    *horn = (*horn - dt).max(0.0);
                    *hit_cd = (*hit_cd - dt).max(0.0);
                    if e.wrecked {
                        continue;
                    }
                    if e.fire > 0.0 {
                        coast_to_kerb(&mut e.pos, &mut e.vel, &mut e.rot, &mut e.wrecked, speed_kmh, target_x, dt);
                        continue;
                    }
                    let mut desired = *cruise;
                    for (j, (op, ok, ow)) in others.iter().enumerate() {
                        if j == i || matches!(ok, Kind::Ice | Kind::IceSheet) {
                            continue;
                        }
                        let dy = op.y - e.pos.y;
                        if dy > 0.0 && dy < 150.0 && (op.x - e.pos.x).abs() < 44.0 {
                            desired = match ok {
                                Kind::Tuk | Kind::Taxi | Kind::Bus if !ow => desired.min(*cruise * 0.85),
                                _ => 10.0,
                            };
                        }
                    }
                    match state {
                        TaxiState::Cruising => {
                            if e.pos.y > *plan_y {
                                // Dive for the kerb and brake, no warning.
                                let side = if e.pos.x > ROAD_X + ROAD_W / 2.0 { 1.0 } else { -1.0 };
                                *target_x = if side > 0.0 { ROAD_X + ROAD_W - 30.0 } else { ROAD_X + 30.0 };
                                *state = TaxiState::Pulling;
                                *horn = 0.4;
                                events.push(HitEvent { kind: Kind::Taxi, pos: e.pos, label: "HORN", score: 0, shake: 0.0 });
                                // Passengers appear on the kerb ahead.
                                let n = self.rng.range_i(1, 3);
                                for k in 0..n {
                                    let px = if side > 0.0 { ROAD_X + ROAD_W + 24.0 + k as f32 * 10.0 } else { ROAD_X - 24.0 - k as f32 * 10.0 };
                                    let mut p = make_person(&mut self.rng, vec2(px, e.pos.y + 90.0 + k as f32 * 12.0), -side, th);
                                    p.boarding = true;
                                    p.stop_x = *target_x;
                                    p.vel = vec2(-side * 60.0, 0.0);
                                    p.behaviour = Behaviour::Ped(PedState::Waiting(1.0));
                                    spawned.push(p);
                                }
                            }
                            drive_toward(&mut e.pos, &mut e.vel, &mut e.rot, desired, *target_x, 40.0, 150.0, dt);
                        }
                        TaxiState::Pulling => {
                            drive_toward(&mut e.pos, &mut e.vel, &mut e.rot, 0.0, *target_x, 90.0, 260.0, dt);
                            if e.vel.y.abs() < 4.0 {
                                e.vel = Vec2::ZERO;
                                *state = TaxiState::Stopped(self.rng.range(2.5, 4.5));
                            }
                        }
                        TaxiState::Stopped(t) => {
                            *t -= dt;
                            if *t <= 0.0 {
                                // Cut back in: straight into the player's lane if the car is close behind.
                                let car_behind = car_pos.y < e.pos.y && e.pos.y - car_pos.y < 380.0;
                                let cur = ((e.pos.x - ROAD_X) / LANE_W).floor().clamp(0.0, LANES as f32 - 1.0) as i32;
                                let inward = if e.pos.x > ROAD_X + ROAD_W / 2.0 { -1 } else { 1 };
                                *target_x = if car_behind { car_pos.x } else { lane_x((cur + inward).clamp(0, LANES as i32 - 1)) };
                                *state = TaxiState::Merging;
                                *horn = 0.6;
                                events.push(HitEvent { kind: Kind::Taxi, pos: e.pos, label: "HORN", score: 0, shake: 0.0 });
                            }
                        }
                        TaxiState::Merging => {
                            drive_toward(&mut e.pos, &mut e.vel, &mut e.rot, desired, *target_x, 32.0, 200.0, dt);
                            if (e.pos.x - *target_x).abs() < 6.0 && e.vel.y / PX_PER_KMH > *cruise * 0.7 {
                                *state = TaxiState::Cruising;
                                *plan_y = if self.rng.chance(0.6) { e.pos.y + self.rng.range(700.0, 1500.0) } else { f32::MAX };
                            }
                        }
                    }
                    *speed_kmh = e.vel.y / PX_PER_KMH;
                }
                Behaviour::Bus { speed_kmh, hit_cd } => {
                    *hit_cd = (*hit_cd - dt).max(0.0);
                    if e.wrecked {
                        continue;
                    }
                    if e.fire > 0.0 {
                        let mut target = e.pos.x;
                        coast_to_kerb(&mut e.pos, &mut e.vel, &mut e.rot, &mut e.wrecked, speed_kmh, &mut target, dt);
                        continue;
                    }
                    let mut desired = *speed_kmh;
                    for (j, (op, ok, _)) in others.iter().enumerate() {
                        if j != i && !matches!(ok, Kind::Ice | Kind::IceSheet) && op.y - e.pos.y > 0.0 && op.y - e.pos.y < 190.0 && (op.x - e.pos.x).abs() < 50.0 {
                            desired = 8.0;
                        }
                    }
                    let v = e.vel.y / PX_PER_KMH;
                    e.vel.y = approach(v, desired, 25.0 * dt) * PX_PER_KMH;
                    e.pos.y += e.vel.y * dt;
                    if e.kind == Kind::Plough && e.vel.y > 20.0 && (e.pos.y - car_pos.y).abs() < VH && self.rng.chance(0.7) {
                        // Grit spraying off the back.
                        particles.spawn(Particle {
                            pos: e.pos + vec2(self.rng.gauss() * 16.0, -PLOUGH_H * 0.5 - 2.0),
                            vel: vec2(self.rng.gauss() * 70.0, -self.rng.range(40.0, 120.0)),
                            life: 0.6,
                            max_life: 0.6,
                            size0: 2.0,
                            size1: 1.5,
                            c0: Color::new(0.42, 0.38, 0.34, 0.95),
                            c1: Color::new(0.42, 0.38, 0.34, 0.0),
                            drag: 2.0,
                            additive: false,
                        });
                    }
                    if self.rng.chance(0.25) {
                        particles.spawn(Particle {
                            pos: e.pos + vec2(self.rng.gauss() * 4.0 + 14.0, -BUS_H * 0.5),
                            vel: vec2(self.rng.gauss() * 25.0, -self.rng.range(20.0, 60.0)),
                            life: 1.3,
                            max_life: 1.3,
                            size0: 6.0,
                            size1: 26.0,
                            c0: Color::new(0.15, 0.15, 0.15, 0.5),
                            c1: Color::new(0.1, 0.1, 0.1, 0.0),
                            drag: 1.0,
                        additive: false,
                        });
                    }
                }
                Behaviour::Gunman { state, timer, burst } => {
                    if e.wrecked {
                        continue;
                    }
                    let dy = e.pos.y - car_pos.y;
                    match state {
                        GunState::Waiting => {
                            if dy > 60.0 && dy < 560.0 {
                                *state = GunState::Firing;
                                *timer = 0.4;
                                *burst = 0;
                            }
                        }
                        GunState::Firing => {
                            if dy < 30.0 || dy > 700.0 {
                                *state = GunState::Waiting;
                            }
                            *timer -= dt;
                            if *timer <= 0.0 {
                                // Aim at where the car will be, with a wobble.
                                let aim = car_pos + vec2(self.rng.gauss() * 30.0, car_speed_px * 0.25 + self.rng.gauss() * 40.0);
                                let v = (aim - e.pos).normalize_or_zero() * 1100.0;
                                let mut b = Entity { kind: Kind::Bullet, pos: e.pos + v.normalize_or_zero() * 12.0, vel: v, dir: 0.0, stop_x: 0.0, behaviour: Behaviour::Bullet { vel: v, life: 1.1 }, variant: 0, phase: 0.0, hit: false, passed: true, shirt: WHITE, skin: WHITE, scale: 1.0, rot: 0.0, fire: 0.0, flung: None, wrecked: false, seen: true, boarding: false, panic: 1.0, dead: false, plan_follow: None };
                                b.seen = true;
                                spawned.push(b);
                                particles.spawn(Particle { pos: e.pos + v.normalize_or_zero() * 10.0, vel: Vec2::ZERO, life: 0.06, max_life: 0.06, size0: 9.0, size1: 2.0, c0: Color::new(1.0, 0.95, 0.6, 1.0), c1: Color::new(1.0, 0.6, 0.1, 0.0), drag: 0.0, additive: false });
                                events.push(HitEvent { kind: Kind::Gunman, pos: e.pos, label: "SHOT", score: 0, shake: 0.0 });
                                *burst += 1;
                                *timer = if *burst % 3 == 0 { self.rng.range(1.0, 1.6) } else { 0.11 };
                            }
                        }
                        GunState::Fleeing => {
                            e.pos.x += e.dir * -160.0 * dt;
                            e.pos.y += 40.0 * dt;
                            e.phase += dt * 10.0;
                        }
                    }
                }
                Behaviour::Bullet { vel, life } => {
                    e.pos += *vel * dt;
                    *life -= dt;
                    if *life <= 0.0 {
                        e.dead = true;
                    }
                }
            }
        }
        // People pushing a dead jeepney keep hold of its back bumper until it is parked.
        let jeeps: Vec<(Vec2, bool)> = self.items.iter().map(|e| (e.pos, e.wrecked)).collect();
        for e in &mut self.items {
            if let Some(j) = e.plan_follow {
                if let Some((jp, done)) = jeeps.get(j) {
                    if *done {
                        e.plan_follow = None;
                        e.boarding = false;
                        e.behaviour = Behaviour::Ped(PedState::Crossing);
                        e.dir = if jp.x > ROAD_X + ROAD_W / 2.0 { 1.0 } else { -1.0 };
                        e.vel = vec2(e.dir * 70.0, 0.0);
                        e.stop_x = if e.dir > 0.0 { ROAD_X + ROAD_W + 60.0 } else { ROAD_X - 60.0 };
                    } else {
                        let k = (e.phase * 10.0) as i32 % 4;
                        e.pos = *jp + vec2(-16.0 + k as f32 * 11.0 + (e.phase * 0.7).sin() * 2.0, -JEEP_H * 0.5 - 14.0);
                    }
                } else {
                    e.plan_follow = None;
                    e.dead = true;
                }
            }
        }
        self.items.append(&mut spawned);

        // --- the flamethrower ---------------------------------------------------
        let mut bailouts: Vec<(Vec2, i32)> = Vec::new();
        if let Some((origin, reach)) = fx.flame {
            for e in &mut self.items {
                if e.hit || e.dead {
                    continue;
                }
                let near_end = e.pos - vec2(0.0, half_len(e.kind));
                if !in_flame(e.pos, origin, reach) && !in_flame(near_end, origin, reach) {
                    continue;
                }
                match &mut e.behaviour {
                    Behaviour::Garbage => {
                        e.hit = true;
                        self.scorch.push((e.pos, 44.0));
                        embers(particles, e.pos, &mut self.rng, 40);
                        events.push(HitEvent { kind: Kind::Garbage, pos: e.pos, label: "BURNED", score: 120, shake: 0.0 });
                    }
                    Behaviour::Cow(state) => {
                        if e.fire <= 0.0 {
                            let side = if e.pos.x > ROAD_X + ROAD_W / 2.0 { 1.0 } else { -1.0 };
                            e.vel = vec2(side * 240.0, 160.0);
                            *state = CowState::Fleeing;
                            e.passed = true;
                            e.fire = 0.01;
                            embers(particles, e.pos, &mut self.rng, 10);
                            let label = match e.kind { Kind::Rhino | Kind::Buffalo => "SNORT!", Kind::Zebra => "STAMPEDE!", Kind::Croc => "HISS!", Kind::Bear => "GROWL!", Kind::Goat => "BLEAT!", _ => "MOO!" };
                            events.push(HitEvent { kind: e.kind, pos: e.pos, label, score: 100, shake: 0.0 });
                        }
                    }
                    Behaviour::Tuk { .. } | Behaviour::Taxi { .. } | Behaviour::Jeepney { .. } => {
                        if e.fire <= 0.0 && !e.wrecked && e.flung.is_none() {
                            e.fire = 0.01;
                            e.passed = true;
                            let riders = if matches!(e.kind, Kind::Taxi | Kind::Jeepney) { self.rng.range_i(2, 4) } else if e.kind == Kind::Tourist { self.rng.range_i(2, 3) } else { 1 };
                            bailouts.push((e.pos, riders));
                            embers(particles, e.pos, &mut self.rng, 14);
                            events.push(HitEvent { kind: e.kind, pos: e.pos, label: "TORCHED!", score: if matches!(e.kind, Kind::Taxi | Kind::Jeepney) { 200 } else { 150 }, shake: 2.0 });
                        }
                    }
                    Behaviour::Bus { .. } | Behaviour::Truck { .. } => {
                        // The big ones burn too: everyone piles off and it rolls to the kerb.
                        if e.fire <= 0.0 && !e.wrecked {
                            e.fire = 0.01;
                            e.passed = true;
                            let bus = e.kind == Kind::Bus;
                            bailouts.push((e.pos, if bus { self.rng.range_i(4, 6) } else { 1 }));
                            embers(particles, e.pos, &mut self.rng, 24);
                            events.push(HitEvent { kind: e.kind, pos: e.pos, label: "TORCHED!", score: if bus { 300 } else { 250 }, shake: 4.0 });
                        }
                    }
                    Behaviour::Ice => {
                        // Melts away in a cloud of steam.
                        e.dead = true;
                        for _ in 0..18 {
                            particles.spawn(Particle { pos: e.pos + vec2(self.rng.gauss() * 30.0 * e.scale, self.rng.gauss() * 16.0 * e.scale), vel: vec2(self.rng.gauss() * 20.0, self.rng.range(30.0, 80.0)), life: self.rng.range(0.6, 1.2), max_life: 1.2, size0: 8.0, size1: 26.0, c0: Color::new(0.95, 0.97, 1.0, 0.6), c1: Color::new(0.95, 0.97, 1.0, 0.0), drag: 0.8, additive: false });
                        }
                        events.push(HitEvent { kind: Kind::Ice, pos: e.pos, label: "MELTED", score: 60, shake: 0.0 });
                    }
                    Behaviour::Ped(state) if e.kind == Kind::Snake => {
                        if e.panic <= 1.0 {
                            e.panic = 2.0;
                            *state = PedState::Crossing;
                            e.passed = true;
                            events.push(HitEvent { kind: Kind::Snake, pos: e.pos, label: "HISS!", score: 60, shake: 0.0 });
                        }
                    }
                    Behaviour::Gunman { state, .. } => {
                        if !matches!(state, GunState::Fleeing) {
                            *state = GunState::Fleeing;
                            e.passed = true;
                            events.push(HitEvent { kind: Kind::Gunman, pos: e.pos, label: "SCARED OFF!", score: 120, shake: 0.0 });
                        }
                    }
                    _ => {}
                }
            }
        }
        for (pos, n) in bailouts {
            let dir = if pos.x > ROAD_X + ROAD_W / 2.0 { 1.0 } else { -1.0 };
            for k in 0..n {
                let mut p = make_person(&mut self.rng, pos + vec2(dir * 22.0, -10.0 + k as f32 * 14.0 - (n - 1) as f32 * 7.0), dir, th);
                p.vel = vec2(dir * 120.0, 0.0);
                p.passed = true;
                p.behaviour = Behaviour::Ped(PedState::Crossing);
                self.items.push(p);
            }
        }

        // Burning things trail fire and smoke.
        for e in &mut self.items {
            if e.fire > 0.0 {
                e.fire += dt;
                let vehicle = matches!(e.kind, Kind::Tuk | Kind::Taxi | Kind::Jeepney | Kind::Tricycle | Kind::Scooter | Kind::Bus | Kind::LumberTruck | Kind::Tourist | Kind::Plough);
                let big = matches!(e.kind, Kind::Bus | Kind::LumberTruck | Kind::Plough);
                let burnt_out = vehicle && e.fire > BURNOUT;
                let rate: f32 = if burnt_out { 0.08 } else if big { 1.8 } else { 0.9 };
                let spread = if big { half_len(e.kind) * 0.7 } else { 12.0 };
                for _ in 0..(rate.ceil() as i32) {
                    if !self.rng.chance(rate / rate.ceil()) {
                        continue;
                    }
                    let hot = !burnt_out && self.rng.chance(0.65);
                    particles.spawn(Particle {
                        pos: e.pos + vec2(self.rng.gauss() * 9.0, self.rng.gauss() * spread),
                        vel: vec2(self.rng.gauss() * 25.0, self.rng.range(20.0, 70.0)),
                        life: if hot { self.rng.range(0.25, 0.5) } else { self.rng.range(0.8, 1.6) },
                        max_life: if hot { 0.5 } else { 1.6 },
                        size0: if hot { 9.0 } else { 8.0 },
                        size1: if hot { 3.0 } else { 34.0 },
                        c0: if hot { Color::new(1.0, 0.75, 0.2, 0.95) } else { Color::new(0.12, 0.11, 0.1, 0.55) },
                        c1: if hot { Color::new(1.0, 0.25, 0.0, 0.0) } else { Color::new(0.1, 0.1, 0.1, 0.0) },
                        drag: 0.8,
                    additive: false,
                    });
                }
            }
        }
        // Barricades burn forever.
        for e in &self.items {
            if e.kind == Kind::Barricade && (e.pos.y - car_pos.y).abs() < VH && self.rng.chance(0.7) {
                let hot = self.rng.chance(0.6);
                particles.spawn(Particle {
                    pos: e.pos + vec2(self.rng.gauss() * 16.0, self.rng.gauss() * 10.0),
                    vel: vec2(self.rng.gauss() * 20.0, self.rng.range(30.0, 90.0)),
                    life: if hot { self.rng.range(0.3, 0.6) } else { self.rng.range(1.0, 2.2) },
                    max_life: if hot { 0.6 } else { 2.2 },
                    size0: if hot { 10.0 } else { 10.0 },
                    size1: if hot { 3.0 } else { 44.0 },
                    c0: if hot { Color::new(1.0, 0.7, 0.15, 0.95) } else { Color::new(0.08, 0.08, 0.08, 0.6) },
                    c1: if hot { Color::new(1.0, 0.2, 0.0, 0.0) } else { Color::new(0.05, 0.05, 0.05, 0.0) },
                    drag: 0.6,
                additive: false,
                });
            }
        }

        // --- collisions with the car -------------------------------------------
        let (cc, hw, hh) = car.hitbox();
        let factor = car.impact_factor();
        let mut spawned: Vec<Entity> = Vec::new();
        for e in &mut self.items {
            if e.dead || e.pos.y < car.y - 200.0 {
                continue;
            }
            // Anything the flamethrower has lit is a hollow shell: driving
            // into it bursts it into embers and costs the car nothing.
            if e.fire > 0.0 {
                let (ehw, ehh) = burning_extent(e.kind);
                if (e.pos.x - cc.x).abs() < hw + ehw + 6.0 && (e.pos.y - cc.y).abs() < hh + ehh + 6.0 {
                    e.dead = true;
                    self.scorch.push((e.pos, (ehw + ehh) * 0.5));
                    let n = 40 + (ehh * 0.6) as i32;
                    for k in 0..(ehh / 30.0).ceil().max(1.0) as i32 {
                        let along = (k as f32 + 0.5) / (ehh / 30.0).ceil().max(1.0) * 2.0 - 1.0;
                        embers(particles, e.pos + vec2(0.0, along * ehh * 0.7), &mut self.rng, n / (ehh / 30.0).ceil().max(1.0) as i32);
                    }
                    dust(particles, e.pos, &mut self.rng, 12);
                    events.push(HitEvent { kind: e.kind, pos: e.pos, label: "VAPORISED!", score: 80, shake: 3.0 });
                }
                continue;
            }
            match &mut e.behaviour {
                Behaviour::Garbage => {
                    if fx.shield && circle_box(e.pos, GARB_R, cc, hw + 14.0, hh + 10.0) {
                        e.hit = true;
                        for _ in 0..3 {
                            debris(particles, e.pos + vec2(self.rng.gauss() * 20.0, self.rng.gauss() * 15.0), car.speed * PX_PER_KMH, &mut self.rng, &[Color::from_hex(0x6b5f52), Color::from_hex(0xe24b3b), Color::from_hex(0x3a8fd9), Color::from_hex(0x2e2c2a), Color::from_hex(0xf0c33c)]);
                        }
                        events.push(HitEvent { kind: Kind::Garbage, pos: e.pos, label: "BUMPED!", score: 60, shake: 3.0 });
                    } else if circle_box(e.pos, GARB_R, cc, hw, hh) {
                        car.apply_damage(0.05 * factor);
                        car.speed *= 0.65;
                        e.hit = true;
                        for _ in 0..2 {
                            debris(particles, e.pos + vec2(self.rng.gauss() * 20.0, self.rng.gauss() * 15.0), car.speed * PX_PER_KMH, &mut self.rng, &[Color::from_hex(0x6b5f52), Color::from_hex(0xe24b3b), Color::from_hex(0x3a8fd9), Color::from_hex(0x2e2c2a), Color::from_hex(0xf0c33c), Color::from_hex(0x4caf50), Color::from_hex(0xf5f0e6)]);
                        }
                        events.push(HitEvent { kind: Kind::Garbage, pos: e.pos, label: "GARBAGE", score: -30, shake: 9.0 });
                    }
                }
                Behaviour::Barricade => {
                    if !e.hit && fx.shield && circle_box(e.pos, 26.0, cc, hw + 14.0, hh + 10.0) {
                        e.hit = true;
                        embers(particles, e.pos, &mut self.rng, 30);
                        events.push(HitEvent { kind: Kind::Barricade, pos: e.pos, label: "BUMPED!", score: 80, shake: 4.0 });
                    } else if !e.hit && circle_box(e.pos, 26.0, cc, hw, hh) {
                        car.apply_damage(0.12 * factor);
                        car.speed *= 0.4;
                        car.on_fire = 2.5;
                        e.hit = true;
                        embers(particles, e.pos, &mut self.rng, 30);
                        events.push(HitEvent { kind: Kind::Barricade, pos: e.pos, label: "BARRICADE!", score: -80, shake: 18.0 });
                    }
                }
                Behaviour::Pipe => {
                    let wet = e.pos + vec2(e.dir * 70.0, 0.0);
                    if circle_box(wet, 90.0, cc, hw, hh) {
                        car.slippery = 0.6;
                        if !e.hit {
                            e.hit = true;
                            events.push(HitEvent { kind: Kind::Pipe, pos: wet, label: "SLIPPERY", score: 0, shake: 2.0 });
                        }
                        if self.rng.chance(0.5) {
                            particles.spawn(Particle { pos: vec2(car.x + self.rng.gauss() * 20.0, car.y - 50.0), vel: vec2(self.rng.gauss() * 120.0, -car.speed * PX_PER_KMH * 0.3), life: 0.4, max_life: 0.4, size0: 3.0, size1: 6.0, c0: Color::new(0.75, 0.85, 0.95, 0.8), c1: Color::new(0.7, 0.8, 0.9, 0.0), drag: 2.0, additive: false });
                        }
                    }
                }
                Behaviour::Cow(state) => {
                    // (hit radius, damage, speed kept, how hard it is thrown aside)
                    let (r, dmg, keep, shove, label, score, shake) = match e.kind {
                        Kind::Buffalo => (26.0, 0.25, 0.08, 80.0, "BUFFALO!", -140, 28.0),
                        Kind::Rhino => (34.0, 0.3, 0.05, 50.0, "RHINO!", -160, 32.0),
                        Kind::Croc => (24.0, 0.2, 0.15, 150.0, "CROC!", -100, 22.0),
                        Kind::Zebra => (22.0, 0.14, 0.3, 190.0, "ZEBRA!", -80, 18.0),
                        Kind::Bear => (28.0, 0.22, 0.1, 60.0, "BEAR!", -140, 26.0),
                        Kind::Goat => (13.0, 0.05, 0.6, 220.0, "GOAT!", -40, 8.0),
                        _ => (20.0, 0.18, 0.15, 150.0, "COW!", -100, 22.0),
                    };
                    let r = r * ANIMAL_SCALE;
                    if !e.hit && fx.shield && circle_box(e.pos, r, cc, hw + 14.0, hh + 10.0) {
                        // Bumped clean off the road, no harm done.
                        e.hit = true;
                        e.passed = true;
                        let side = if e.pos.x > car.x { 1.0 } else { -1.0 };
                        e.vel = vec2(side * (260.0 + car.speed * 1.5), 120.0 + car.speed);
                        e.rot = 0.0;
                        *state = CowState::Fleeing;
                        dust(particles, e.pos, &mut self.rng, 16);
                        events.push(HitEvent { kind: e.kind, pos: e.pos, label: "BUMPED!", score: 100, shake: 4.0 });
                    } else if !e.hit && circle_box(e.pos, r, cc, hw, hh) {
                        car.apply_damage(dmg * factor);
                        car.speed *= keep;
                        e.hit = true;
                        let side = if e.pos.x > car.x { 1.0 } else { -1.0 };
                        e.vel = vec2(side * shove, shove * 0.55);
                        e.rot = 0.0;
                        *state = CowState::Fleeing;
                        dust(particles, e.pos, &mut self.rng, 14);
                        events.push(HitEvent { kind: e.kind, pos: e.pos, label, score, shake });
                    }
                }
                Behaviour::Ice => {
                    let (rx, ry) = (ICE_W * 0.5 * e.scale, ICE_H * 0.5 * e.scale);
                    let (dx, dy) = ((cc.x - e.pos.x) / rx, (cc.y - e.pos.y) / ry);
                    if dx * dx + dy * dy < 1.0 && car.speed > 5.0 {
                        car.slippery = car.slippery.max(0.9);
                        if !e.hit {
                            e.hit = true;
                            car.lat_vel += self.rng.gauss() * 140.0 * (car.speed / MAX_SPEED).max(0.3);
                            events.push(HitEvent { kind: Kind::Ice, pos: e.pos, label: "ICE!", score: -10, shake: 3.0 });
                        }
                        if self.rng.chance(0.4) {
                            particles.spawn(Particle { pos: vec2(car.x + self.rng.gauss() * 20.0, car.y - 40.0), vel: vec2(self.rng.gauss() * 100.0, -car.speed * PX_PER_KMH * 0.2), life: 0.35, max_life: 0.35, size0: 3.0, size1: 5.0, c0: Color::new(0.9, 0.95, 1.0, 0.7), c1: Color::new(0.9, 0.95, 1.0, 0.0), drag: 2.0, additive: false });
                        }
                    }
                }
                Behaviour::IceSheet { len, drift } => {
                    if (cc.y - e.pos.y).abs() < *len / 2.0 + hh && (cc.x - e.pos.x).abs() < LANE_W / 2.0 + hw * 0.3 && car.speed > 5.0 {
                        car.slippery = car.slippery.max(0.9);
                        // The camber throws the car sideways, harder the faster it goes;
                        // past about 70 km/h the steering cannot hold it.
                        car.lat_vel += *drift * (450.0 + car.speed * 4.0) * dt;
                        if !e.hit {
                            e.hit = true;
                            events.push(HitEvent { kind: Kind::IceSheet, pos: vec2(car.x, car.y), label: "SLIDING!", score: -10, shake: 4.0 });
                        }
                        if self.rng.chance(0.5) {
                            particles.spawn(Particle { pos: vec2(car.x - *drift * 18.0 + self.rng.gauss() * 10.0, car.y - 30.0 + self.rng.gauss() * 20.0), vel: vec2(-*drift * self.rng.range(60.0, 160.0), -car.speed * PX_PER_KMH * 0.15), life: 0.4, max_life: 0.4, size0: 3.0, size1: 6.0, c0: Color::new(0.92, 0.96, 1.0, 0.75), c1: Color::new(0.92, 0.96, 1.0, 0.0), drag: 2.0, additive: false });
                        }
                    }
                }
                Behaviour::Rock { state, vx, cd } => {
                    if *cd > 0.0 {
                        continue;
                    }
                    let (rhw, rhh) = (ROCK_W * 0.42 * e.scale, ROCK_H * 0.42 * e.scale);
                    let ox = (hw + rhw) - (e.pos.x - cc.x).abs();
                    let oy = (hh + rhh) - (e.pos.y - cc.y).abs();
                    if ox <= 0.0 || oy <= 0.0 {
                        continue;
                    }
                    let sign = if e.pos.x >= cc.x { 1.0 } else { -1.0 };
                    *cd = 0.6;
                    if fx.shield {
                        e.dir = sign;
                        e.stop_x = if sign > 0.0 { RIGHT_LIMIT + 40.0 } else { LEFT_LIMIT - 40.0 };
                        *vx = sign * (320.0 + car.speed * 2.0);
                        *state = RockState::Rolling;
                        e.passed = true;
                        debris(particles, e.pos, car.speed * PX_PER_KMH, &mut self.rng, &[Color::from_hex(0x6e6b6a), Color::from_hex(0x8d8a88)]);
                        events.push(HitEvent { kind: Kind::Rock, pos: e.pos, label: "BUMPED!", score: 100, shake: 4.0 });
                    } else {
                        let rolling = matches!(state, RockState::Rolling);
                        car.apply_damage(if rolling { 0.16 } else { 0.09 } * factor);
                        car.speed *= if rolling { 0.35 } else { 0.5 };
                        e.dir = sign;
                        e.stop_x = (e.pos.x + sign * 90.0).clamp(ROAD_X - 60.0, ROAD_X + ROAD_W + 60.0);
                        *vx = sign * 160.0;
                        *state = RockState::Rolling;
                        debris(particles, e.pos, car.speed * PX_PER_KMH, &mut self.rng, &[Color::from_hex(0x6e6b6a), Color::from_hex(0x4e4b4a)]);
                        events.push(HitEvent { kind: Kind::Rock, pos: e.pos, label: "BOULDER!", score: -80, shake: 16.0 });
                    }
                }
                Behaviour::Flood { len } => {
                    let half = *len / 2.0;
                    if (cc.y - e.pos.y).abs() < half + hh {
                        car.slippery = 0.4;
                        let excess = (car.speed - 60.0).max(0.0);
                        car.speed -= excess * 1.8 * dt;
                        if !e.hit {
                            e.hit = true;
                            events.push(HitEvent { kind: Kind::Flood, pos: vec2(car.x, car.y), label: "FLOOD", score: 0, shake: 3.0 });
                        }
                        if car.speed > 15.0 && self.rng.chance(0.8) {
                            particles.spawn(Particle { pos: vec2(car.x + self.rng.gauss() * 26.0, car.y - 40.0), vel: vec2(self.rng.gauss() * 160.0, -car.speed * PX_PER_KMH * 0.2 + self.rng.gauss() * 60.0), life: 0.45, max_life: 0.45, size0: 4.0, size1: 8.0, c0: Color::new(0.7, 0.8, 0.9, 0.85), c1: Color::new(0.6, 0.7, 0.85, 0.0), drag: 2.0, additive: false });
                        }
                    }
                }
                Behaviour::Jeepney { speed_kmh, target_x, horn, hit_cd, .. } => {
                    if *hit_cd > 0.0 {
                        continue;
                    }
                    if let Some(mut ev) = vehicle_collision(e_fields(&mut e.pos, &mut e.rot, &mut e.flung, &mut e.passed, e.wrecked, e.kind), speed_kmh, target_x, horn, hit_cd, JEEP_W * 0.46, JEEP_H * 0.48, 0.14, 0.06, false, false, car, cc, hw, hh, factor, fx, particles, &mut self.rng) {
                        if ev.label == "TUK TUK!" {
                            ev.label = "JEEPNEY!";
                            ev.score = -80;
                        }
                        events.push(ev);
                    }
                }
                Behaviour::Truck { speed_kmh, .. } => {
                    let (thw, thh) = (TRUCK_W * 0.47, TRUCK_H * 0.48);
                    let ox = (hw + thw) - (e.pos.x - cc.x).abs();
                    let oy = (hh + thh) - (e.pos.y - cc.y).abs();
                    if ox > 0.0 && oy > 0.0 && fx.shield && e.phase > 0.0 {
                        e.phase = -0.6;
                        let sign = if e.pos.x >= cc.x { 1.0 } else { -1.0 };
                        e.pos.x += sign * (ox + 10.0);
                        e.rot = sign * 0.2;
                        *speed_kmh = (*speed_kmh - 10.0).max(8.0);
                        dust(particles, e.pos, &mut self.rng, 10);
                        events.push(HitEvent { kind: Kind::LumberTruck, pos: e.pos, label: "SHOVED!", score: 100, shake: 6.0 });
                    } else if ox > 0.0 && oy > 0.0 && e.phase > 0.0 {
                        e.phase = -0.45;
                        if oy < ox {
                            if car.y < e.pos.y {
                                let rel = (car.speed - *speed_kmh).max(0.0);
                                car.apply_damage(0.16 * (rel / 70.0).clamp(0.25, 1.5));
                                car.speed = (*speed_kmh * 0.9).min(car.speed);
                                car.y -= oy;
                                events.push(HitEvent { kind: Kind::LumberTruck, pos: e.pos, label: "TRUCK!", score: -90, shake: 18.0 });
                            } else {
                                car.y += oy;
                            }
                        } else {
                            let sign = if e.pos.x > cc.x { 1.0 } else { -1.0 };
                            car.apply_damage(0.06 * factor);
                            car.x -= sign * ox;
                            car.lat_vel = -sign * 220.0;
                            events.push(HitEvent { kind: Kind::LumberTruck, pos: e.pos, label: "SCRAPE", score: -30, shake: 10.0 });
                        }
                    }
                }
                Behaviour::Log { vy } => {
                    let (lhw, lhh) = (LOG_W * 0.48, LOG_H * 0.5);
                    let ox = (hw + lhw) - (e.pos.x - cc.x).abs();
                    let oy = (hh + lhh) - (e.pos.y - cc.y).abs();
                    if ox > 0.0 && oy > 0.0 && !e.hit && fx.shield {
                        e.hit = true;
                        *vy = car.speed * PX_PER_KMH * 0.9 + 200.0;
                        e.rot += self.rng.gauss() * 0.6;
                        debris(particles, e.pos, car.speed * PX_PER_KMH, &mut self.rng, &[Color::from_hex(0x7a5a38), Color::from_hex(0xc9a86a)]);
                        events.push(HitEvent { kind: Kind::Log, pos: e.pos, label: "BUMPED!", score: 100, shake: 4.0 });
                    } else if ox > 0.0 && oy > 0.0 && !e.hit {
                        e.hit = true;
                        let rolling = vy.abs() > 20.0;
                        car.apply_damage(if rolling { 0.15 } else { 0.08 } * factor);
                        car.speed *= if rolling { 0.3 } else { 0.55 };
                        // The log gets knocked along.
                        *vy = car.speed * PX_PER_KMH * 0.4;
                        e.rot += self.rng.gauss() * 0.4;
                        debris(particles, e.pos, car.speed * PX_PER_KMH, &mut self.rng, &[Color::from_hex(0x7a5a38), Color::from_hex(0xc9a86a), Color::from_hex(0x5a3e24)]);
                        events.push(HitEvent { kind: Kind::Log, pos: e.pos, label: "LOG!", score: -70, shake: 16.0 });
                    }
                }
                Behaviour::Pothole => {
                    if e.phase >= 0.0 && !fx.shield && circle_box(e.pos, 15.0, cc, hw * 0.7, hh * 0.6) {
                        car.apply_damage(0.04 * factor);
                        car.speed *= 0.78;
                        e.phase = -1.0;
                        dust(particles, e.pos, &mut self.rng, 6);
                        events.push(HitEvent { kind: Kind::Pothole, pos: e.pos, label: "POTHOLE", score: -20, shake: 11.0 });
                    }
                }
                Behaviour::Wire { state, land, hit_cd } => {
                    if *hit_cd <= 0.0 && !matches!(state, WireState::Hanging) {
                        let t = match state { WireState::Falling(t) => *t, _ => 1.0 };
                        let end = e.pos + (*land - e.pos) * t;
                        let mut zapped = false;
                        for k in 0..8 {
                            let p = e.pos + (end - e.pos) * (k as f32 / 7.0);
                            if circle_box(p, 6.0, cc, hw, hh) {
                                zapped = true;
                                break;
                            }
                        }
                        if zapped && !fx.shield {
                            *hit_cd = 0.9;
                            car.apply_damage(0.08);
                            car.speed *= 0.85;
                            for _ in 0..24 {
                                particles.spawn(Particle { pos: vec2(car.x + self.rng.gauss() * 22.0, car.y + self.rng.gauss() * 40.0), vel: vec2(self.rng.gauss() * 200.0, self.rng.gauss() * 200.0), life: 0.3, max_life: 0.3, size0: 3.5, size1: 0.5, c0: Color::new(0.8, 0.95, 1.0, 1.0), c1: Color::new(0.3, 0.6, 1.0, 0.0), drag: 2.5, additive: false });
                            }
                            events.push(HitEvent { kind: Kind::Wire, pos: vec2(car.x, car.y), label: "ZAP!", score: -40, shake: 12.0 });
                        }
                    }
                }
                Behaviour::Ped(state) => {
                    let snake = e.kind == Kind::Snake;
                    if snake {
                        if !e.hit && circle_box(e.pos, 8.0, cc, hw * 0.8, hh * 0.9) {
                            e.hit = true;
                            e.dead = true;
                            car.apply_damage(0.015);
                            events.push(HitEvent { kind: Kind::Snake, pos: e.pos, label: "SNAKE!", score: -20, shake: 9.0 });
                        }
                        continue;
                    }
                    let r = 7.0;
                    let can_hit = !matches!(state, PedState::Flung(_) | PedState::Dazed(_));
                    if can_hit && !e.hit && fx.shield && circle_box(e.pos, r, cc, hw + 14.0, hh + 10.0) {
                        e.hit = true;
                        let side = if e.pos.x > car.x { 1.0 } else { -1.0 };
                        *state = PedState::Flung(Fling::launched(vec2(side * 4.0, 1.0), 900.0 + car.speed * 2.0, self.rng.range(-18.0, 18.0)));
                        events.push(HitEvent { kind: e.kind, pos: e.pos, label: "SCATTER!", score: 50, shake: 2.0 });
                        continue;
                    }
                    if can_hit && !e.hit && circle_box(e.pos, r, cc, hw, hh) {
                        car.apply_damage(0.04 * factor);
                        car.speed = (car.speed - 20.0).max(0.0);
                        e.hit = true;
                        let dir = vec2((e.pos.x - car.x) * 1.5, (e.pos.y - car.y).abs() + 40.0);
                        *state = PedState::Flung(Fling::new(dir, 260.0 + car.speed * 2.5, self.rng.range(-12.0, 12.0)));
                        events.push(HitEvent { kind: e.kind, pos: e.pos, label: "OOF!", score: -50, shake: 8.0 });
                    }
                }
                Behaviour::Tuk { speed_kmh, target_x, horn, hit_cd, .. } => {
                    if *hit_cd > 0.0 {
                        continue;
                    }
                    let scooter = e.kind == Kind::Scooter;
                    // A scooter is a fraction of the car's weight; a tricycle not much more.
                    let (vhw, vhh, rd, sd) = if scooter { (SCOOT_W * 0.5, SCOOT_H * 0.48, 0.02, 0.01) } else if e.kind == Kind::Tricycle { (TRI_W * 0.48, TRI_H * 0.47, 0.05, 0.025) } else if e.kind == Kind::Tourist { (TOUR_W * 0.46, TOUR_H * 0.47, 0.11, 0.05) } else { (TUK_W * 0.45, TUK_H * 0.47, 0.10, 0.05) };
                    if let Some(mut ev) = vehicle_collision(e_fields(&mut e.pos, &mut e.rot, &mut e.flung, &mut e.passed, e.wrecked, e.kind), speed_kmh, target_x, horn, hit_cd, vhw, vhh, rd, sd, e.kind != Kind::Tourist, scooter, car, cc, hw, hh, factor, fx, particles, &mut self.rng) {
                        // The rider comes off whenever the machine goes flying, shield or not.
                        let thrown = ev.label == "LAUNCHED!" || (ev.label == "TUK TUK!" && e.flung.is_some());
                        if scooter && ev.label == "TUK TUK!" {
                            ev.label = "SCOOTER!";
                            ev.score = -40;
                        }
                        if e.kind == Kind::Tricycle && ev.label == "TUK TUK!" {
                            ev.label = "TRICYCLE!";
                            ev.score = -50;
                        }
                        if e.kind == Kind::Tourist && ev.label == "TUK TUK!" {
                            ev.label = "TOURIST!";
                            ev.score = -60;
                        }
                        if thrown {
                            let sign = if e.pos.x >= cc.x { 1.0 } else { -1.0 };
                            let mut p = make_person(&mut self.rng, e.pos + vec2(-sign * 18.0, -8.0), -sign, th);
                            p.behaviour = Behaviour::Ped(PedState::Flung(Fling::new(vec2(-sign * 2.0, 1.0), 260.0, self.rng.range(-10.0, 10.0))));
                            p.vel = vec2(-sign * 110.0, 0.0);
                            p.passed = true;
                            spawned.push(p);
                        }
                        events.push(ev);
                    }
                }
                Behaviour::Taxi { speed_kmh, target_x, horn, hit_cd, state, .. } => {
                    if *hit_cd > 0.0 {
                        continue;
                    }
                    if let Some(mut ev) = vehicle_collision(e_fields(&mut e.pos, &mut e.rot, &mut e.flung, &mut e.passed, e.wrecked, e.kind), speed_kmh, target_x, horn, hit_cd, TAXI_W * 0.46, TAXI_H * 0.47, 0.12, 0.06, false, false, car, cc, hw, hh, factor, fx, particles, &mut self.rng) {
                        if ev.label == "SHOVED!" {
                            *state = TaxiState::Cruising;
                        }
                        if ev.label == "TUK TUK!" {
                            ev.label = "TAXI!";
                            ev.score = -70;
                        }
                        events.push(ev);
                    }
                }
                Behaviour::Bus { speed_kmh, hit_cd } => {
                    if *hit_cd > 0.0 {
                        continue;
                    }
                    let plough = e.kind == Kind::Plough;
                    let (bhw, bhh) = if plough { (PLOUGH_W * 0.47, PLOUGH_H * 0.48) } else { (BUS_W * 0.47, BUS_H * 0.48) };
                    let ox = (hw + bhw) - (e.pos.x - cc.x).abs();
                    let oy = (hh + bhh) - (e.pos.y - cc.y).abs();
                    if ox > 0.0 && oy > 0.0 && fx.shield {
                        *hit_cd = 0.6;
                        e.passed = true;
                        let sign = if e.pos.x >= cc.x { 1.0 } else { -1.0 };
                        e.pos.x += sign * (ox + 10.0);
                        e.rot = sign * 0.25;
                        *speed_kmh = (*speed_kmh - 10.0).max(10.0);
                        dust(particles, e.pos, &mut self.rng, 10);
                        events.push(HitEvent { kind: e.kind, pos: e.pos, label: "SHOVED!", score: 100, shake: 6.0 });
                    } else if ox > 0.0 && oy > 0.0 {
                        *hit_cd = 0.5;
                        e.hit = true;
                        if oy < ox {
                            if car.y < e.pos.y {
                                let rel = (car.speed - *speed_kmh).max(0.0);
                                car.apply_damage(0.15 * (rel / 70.0).clamp(0.25, 1.5));
                                car.speed = (*speed_kmh * 0.9).min(car.speed);
                                car.y -= oy;
                                events.push(HitEvent { kind: e.kind, pos: e.pos, label: if plough { "PLOUGH!" } else { "BUS!" }, score: -80, shake: 16.0 });
                            } else {
                                car.apply_damage(0.04);
                                car.speed += 6.0;
                                car.y += oy;
                                events.push(HitEvent { kind: e.kind, pos: e.pos, label: "BUMPED", score: -20, shake: 6.0 });
                            }
                        } else {
                            let sign = if e.pos.x > cc.x { 1.0 } else { -1.0 };
                            car.apply_damage(0.06 * factor);
                            car.x -= sign * ox;
                            car.lat_vel = -sign * 220.0;
                            events.push(HitEvent { kind: e.kind, pos: e.pos, label: "SCRAPE", score: -30, shake: 10.0 });
                        }
                    }
                }
                Behaviour::Gunman { state, .. } => {
                    if !e.wrecked && e.flung.is_none() && circle_box(e.pos, 8.0, cc, hw + if fx.shield { 14.0 } else { 0.0 }, hh) {
                        let side = if e.pos.x > car.x { 1.0 } else { -1.0 };
                        if fx.shield {
                            e.flung = Some(Fling::launched(vec2(side * 4.0, 1.0), 900.0 + car.speed * 2.0, self.rng.range(-18.0, 18.0)));
                            events.push(HitEvent { kind: Kind::Gunman, pos: e.pos, label: "LAUNCHED!", score: 120, shake: 3.0 });
                        } else {
                            car.apply_damage(0.03 * factor);
                            e.flung = Some(Fling::new(vec2(side * 1.5, 1.0), 260.0 + car.speed * 2.5, self.rng.range(-12.0, 12.0)));
                            events.push(HitEvent { kind: Kind::Gunman, pos: e.pos, label: "OOF!", score: 20, shake: 6.0 });
                        }
                        *state = GunState::Waiting;
                        e.passed = true;
                    }
                }
                Behaviour::Bullet { .. } => {
                    if fx.shield && circle_box(e.pos, 4.0, cc, hw + 14.0, hh + 10.0) {
                        e.dead = true;
                        for _ in 0..5 {
                            particles.spawn(Particle { pos: e.pos, vel: vec2(self.rng.gauss() * 200.0, self.rng.gauss() * 200.0), life: 0.2, max_life: 0.2, size0: 2.5, size1: 0.5, c0: Color::new(0.75, 0.9, 1.0, 1.0), c1: Color::new(0.4, 0.7, 1.0, 0.0), drag: 3.0, additive: false });
                        }
                        events.push(HitEvent { kind: Kind::Bullet, pos: e.pos, label: "DEFLECTED", score: 30, shake: 1.0 });
                    } else if circle_box(e.pos, 4.0, cc, hw, hh) {
                        e.dead = true;
                        car.apply_damage(0.02);
                        for _ in 0..6 {
                            particles.spawn(Particle { pos: e.pos, vel: vec2(self.rng.gauss() * 160.0, self.rng.gauss() * 160.0), life: 0.25, max_life: 0.25, size0: 2.5, size1: 0.5, c0: Color::new(1.0, 0.9, 0.5, 1.0), c1: Color::new(1.0, 0.5, 0.1, 0.0), drag: 3.0, additive: false });
                        }
                        events.push(HitEvent { kind: Kind::Bullet, pos: e.pos, label: "PING", score: -10, shake: 3.0 });
                    }
                }
            }
        }
        self.items.append(&mut spawned);

        // Score for clean passes, and retire what is behind or gone.
        for e in &mut self.items {
            if !e.passed && !e.hit && e.pos.y < car.y - 90.0 && matches!(e.kind, Kind::Cow | Kind::Buffalo | Kind::Rhino | Kind::Zebra | Kind::Croc | Kind::Snake | Kind::Ped | Kind::Barricade | Kind::Wire | Kind::Log) {
                e.passed = true;
                events.push(HitEvent { kind: e.kind, pos: e.pos, label: "", score: 10, shake: 0.0 });
            }
        }
        let car_y = car.y;
        self.scorch.retain(|(p, _)| p.y > car_y - 500.0);
        self.items.retain(|e| {
            if e.dead {
                return false;
            }
            let gone = match e.kind {
                Kind::Garbage | Kind::Pipe | Kind::Leak | Kind::Barricade | Kind::Gunman | Kind::Pothole | Kind::Wire | Kind::Flood | Kind::Log => e.hit && e.kind == Kind::Garbage || e.pos.y < car_y - 600.0,
                Kind::Tuk | Kind::Taxi | Kind::Bus | Kind::Scooter | Kind::Jeepney | Kind::Tricycle | Kind::LumberTruck | Kind::Tourist | Kind::Plough => e.pos.y < car_y - 900.0 || e.pos.y > car_y + 1600.0,
                Kind::Bullet => e.pos.y < car_y - 300.0 || e.pos.y > car_y + 1200.0,
                _ => e.pos.y < car_y - 420.0 || e.pos.x < -80.0 || e.pos.x > VW + 80.0,
            };
            !gone
        });
    }

    pub fn draw(&self, to_screen: &dyn Fn(Vec2) -> Vec2, time: f32) {
        for (pos, r) in &self.scorch {
            let s = to_screen(*pos);
            if s.y > -40.0 && s.y < VH + 40.0 {
                soft_ellipse(s.x, s.y, *r, *r * 0.7, Color::new(0.05, 0.04, 0.03, 0.7), 3);
            }
        }
        // Wet patches and glazed stretches under everything else.
        for e in &self.items {
            if let Behaviour::IceSheet { len, drift } = &e.behaviour {
                let (y0, y1) = (e.pos.y - len / 2.0, e.pos.y + len / 2.0);
                let top = to_screen(vec2(e.pos.x, y1));
                let bot = to_screen(vec2(e.pos.x, y0));
                if bot.y > -40.0 && top.y < VH + 40.0 {
                    // Thin strips, each placed by the curve at its own y.
                    let x0 = e.pos.x - LANE_W / 2.0;
                    let mut y = y0;
                    while y < y1 {
                        let h = (y1 - y).min(STRIP_H);
                        let p = to_screen(vec2(x0, y + h));
                        draw_rectangle(p.x, p.y, LANE_W, h, Color::new(0.72, 0.86, 1.0, 0.4));
                        draw_rectangle(p.x, p.y, LANE_W, h, Color::new(0.45, 0.62, 0.8, 0.18));
                        draw_rectangle(p.x, p.y, 3.0, h, Color::new(1.0, 1.0, 1.0, 0.5));
                        draw_rectangle(p.x + LANE_W - 3.0, p.y, 3.0, h, Color::new(1.0, 1.0, 1.0, 0.5));
                        y += h;
                    }
                    // Frosted ends.
                    for yy in [y0, y1] {
                        let p = to_screen(vec2(x0, yy));
                        draw_rectangle(p.x, p.y - 3.0, LANE_W, 6.0, Color::new(1.0, 1.0, 1.0, 0.55));
                    }
                    // Glints sweeping the way the camber runs, and skid scuffs.
                    let mut r = Rng::from_parts(e.pos.y as i64, 0x1CE);
                    for k in 0..8 {
                        let wy = r.range(y0 + 10.0, y1 - 10.0);
                        let wx = x0 + (r.range(0.0, LANE_W) + time * 60.0 * drift).rem_euclid(LANE_W);
                        let len_g = r.range(8.0, 22.0);
                        let p = to_screen(vec2(wx, wy));
                        let a = 0.25 + 0.3 * ((time * 2.5 + k as f32).sin() * 0.5 + 0.5);
                        draw_line(p.x - len_g, p.y + 3.0, p.x + len_g, p.y - 3.0, 1.5, alpha(WHITE, a));
                    }
                    for _ in 0..3 {
                        let wx = x0 + r.range(20.0, LANE_W - 20.0);
                        let wy = r.range(y0 + 20.0, y1 - 20.0);
                        let p = to_screen(vec2(wx, wy));
                        let q = to_screen(vec2(wx + drift * r.range(20.0, 50.0), wy - r.range(30.0, 60.0)));
                        draw_line(p.x, p.y, q.x, q.y, 2.0, alpha(Color::from_hex(0x2a2d33), 0.35));
                    }
                }
            }
            if let Behaviour::Flood { len } = &e.behaviour {
                let top = to_screen(e.pos + vec2(0.0, len / 2.0));
                let bot = to_screen(e.pos - vec2(0.0, len / 2.0));
                if bot.y > -40.0 && top.y < VH + 40.0 {
                    let w = Color::new(0.33, 0.4, 0.42, 0.72);
                    let (y0, y1) = (e.pos.y - len / 2.0, e.pos.y + len / 2.0);
                    let mut y = y0;
                    while y < y1 {
                        let h = (y1 - y).min(STRIP_H);
                        let p = to_screen(vec2(ROAD_X - 20.0, y + h));
                        draw_rectangle(p.x, p.y, ROAD_W + 40.0, h, w);
                        y += h;
                    }
                    for k in 0..6 {
                        let wy = y0 + len * (k as f32 + 0.5) / 6.0;
                        let g = ((time * 2.0 + k as f32) * 1.3).sin() * 14.0;
                        let p = to_screen(vec2(ROAD_X + 80.0 + k as f32 * 70.0 + g, wy));
                        draw_ellipse(p.x, p.y, 26.0, 3.0, 0.0, alpha(Color::from_hex(0xcfe3ff), 0.25));
                    }
                }
            }
            if matches!(e.kind, Kind::Pipe | Kind::Leak) {
                let s = to_screen(e.pos + vec2(e.dir * 70.0, 0.0));
                if s.y > -120.0 && s.y < VH + 120.0 {
                    soft_ellipse(s.x, s.y, 95.0, 70.0, Color::new(0.2, 0.26, 0.34, 0.45), 3);
                    let g = (time * 3.0 + e.phase).sin() * 6.0;
                    draw_ellipse(s.x - 20.0 + g, s.y - 12.0, 18.0, 4.0, 0.2, alpha(Color::from_hex(0xcfe3ff), 0.25));
                }
            }
        }
        // Ground layer: statics and animals, then vehicles, then bullets.
        for layer in 0..3 {
            for e in &self.items {
                let s = to_screen(e.pos);
                if s.y < -120.0 || s.y > VH + 120.0 {
                    continue;
                }
                let ra = crate::curve::angle(e.pos.y);
                let is_vehicle = matches!(e.kind, Kind::Tuk | Kind::Taxi | Kind::Bus | Kind::Scooter | Kind::Jeepney | Kind::Tricycle | Kind::LumberTruck | Kind::Tourist | Kind::Plough);
                let lyr = if e.kind == Kind::Bullet { 2 } else if is_vehicle { 1 } else { 0 };
                if lyr != layer {
                    continue;
                }
                match &e.behaviour {
                    Behaviour::Pothole => draw_sprite(&self.pothole, s, POT_W, POT_H, ra, WHITE),
                    Behaviour::Wire { state, land, .. } => {
                        if !matches!(state, WireState::Hanging) {
                            let t = match state { WireState::Falling(t) => *t, _ => 1.0 };
                            let end_w = e.pos + (*land - e.pos) * t;
                            let a = s;
                            let b = to_screen(end_w);
                            // Shadow, then the cable with a sag, then a glowing tip.
                            draw_line(a.x + 6.0, a.y + 8.0, b.x + 6.0, b.y + 8.0, 2.0, alpha(BLACK, 0.3));
                            let mid = vec2((a.x + b.x) / 2.0 + (time * 9.0).sin() * 2.0, (a.y + b.y) / 2.0 + 6.0);
                            draw_line(a.x, a.y, mid.x, mid.y, 2.2, Color::from_hex(0x1c1a18));
                            draw_line(mid.x, mid.y, b.x, b.y, 2.2, Color::from_hex(0x1c1a18));
                            let glow = 0.6 + 0.4 * (time * 25.0).sin();
                            draw_circle(b.x, b.y, 4.0 * glow, Color::new(0.7, 0.9, 1.0, 0.8));
                            draw_circle(b.x, b.y, 8.0 * glow, Color::new(0.4, 0.7, 1.0, 0.25));
                        }
                    }
                    Behaviour::Ice => {
                        draw_sprite(&self.ice, s, ICE_W * e.scale, ICE_H * e.scale, ra, WHITE);
                        // A drifting glint so it reads as glass.
                        let g = (time * 1.3 + e.phase).sin() * ICE_W * 0.3 * e.scale;
                        draw_ellipse(s.x + g, s.y - 4.0, 14.0, 2.5, -0.25, alpha(WHITE, 0.3));
                    }
                    Behaviour::IceSheet { .. } => {}
                    Behaviour::Rock { state, .. } => {
                        let lift = if matches!(state, RockState::Rolling) { 3.0 } else { 0.0 };
                        let (w, h) = (ROCK_W * e.scale, ROCK_H * e.scale);
                        draw_sprite(&self.boulders[e.variant % 2], s + SHADOW_OFFSET * 0.8, w, h, e.rot, alpha(BLACK, SHADOW_ALPHA));
                        draw_sprite(&self.boulders[e.variant % 2], s - vec2(0.0, lift), w, h, e.rot, WHITE);
                    }
                    Behaviour::Garbage => draw_sprite(&self.garbage[e.variant], s, GARB_W * GARB_SCALE, GARB_H * GARB_SCALE, ra, WHITE),
                    Behaviour::Barricade => {
                        draw_sprite(&self.barricade, s, BAR_W, BAR_H, 0.0, WHITE);
                        let flicker = 0.8 + 0.2 * (time * 37.0 + e.phase).sin();
                        soft_ellipse(s.x, s.y - 6.0, 34.0 * flicker, 26.0 * flicker, Color::new(1.0, 0.5, 0.1, 0.3), 3);
                    }
                    Behaviour::Pipe => {
                        if e.kind == Kind::Pipe {
                            draw_sprite(&self.pipe, s, PIPE_W, PIPE_H, if e.dir > 0.0 { 0.0 } else { std::f32::consts::PI }, WHITE);
                        } else {
                            draw_rectangle(s.x - 8.0, s.y - 10.0, 16.0, 20.0, Color::from_hex(0x2a2a2e));
                            for k in 0..4 {
                                draw_rectangle(s.x - 6.0, s.y - 8.0 + k as f32 * 5.0, 12.0, 2.0, Color::from_hex(0x111));
                            }
                        }
                    }
                    Behaviour::Flood { .. } => {}
                    Behaviour::Jeepney { horn, state, .. } => {
                        draw_vehicle(&self.jeepneys[e.variant], e, s, JEEP_W, JEEP_H, time);
                        if *horn > 0.0 && e.fire <= 0.0 && !e.wrecked {
                            horn_rings(s, JEEP_H, *horn, time);
                        }
                        if matches!(state, JeepState::Stalling | JeepState::Stalled(_) | JeepState::Pushing) && (time * 6.0).sin() > 0.0 {
                            for (dx, dy) in [(-17.0, -55.0), (17.0, -55.0), (-17.0, 55.0), (17.0, 55.0)] {
                                draw_circle(s.x + dx, s.y + dy, 3.5, Color::from_hex(0xffb020));
                            }
                        }
                    }
                    Behaviour::Truck { .. } => {
                        draw_vehicle(&self.truck, e, s, TRUCK_W, TRUCK_H, time);
                    }
                    Behaviour::Log { vy } => {
                        let rot = e.rot + ra;
                        draw_sprite(&self.log, s + SHADOW_OFFSET * 0.7, LOG_W, LOG_H, rot, alpha(BLACK, SHADOW_ALPHA));
                        draw_sprite(&self.log, s, LOG_W, LOG_H, rot, WHITE);
                        if vy.abs() > 1.0 {
                            // Rolling: a highlight stripe sweeps along the barrel.
                            let t = (e.phase.sin() * 0.5 + 0.5) * LOG_H * 0.6 - LOG_H * 0.3;
                            let (sn, cs) = rot.sin_cos();
                            draw_line(s.x - cs * 44.0 - sn * t, s.y - sn * 44.0 + cs * t, s.x + cs * 44.0 - sn * t, s.y + sn * 44.0 + cs * t, 2.0, alpha(WHITE, 0.25));
                        }
                    }
                    Behaviour::Cow(state) => {
                        let rot = match state {
                            CowState::Crossing => e.dir * std::f32::consts::FRAC_PI_2 + (e.phase * 0.5).sin() * 0.05,
                            CowState::Standing(_) => e.dir * std::f32::consts::FRAC_PI_2 + (e.phase * 0.3).sin() * 0.03,
                            CowState::Fleeing => e.vel.x.atan2(e.vel.y) + (e.phase * 2.0).sin() * 0.12,
                        };
                        let rot = rot + ra;
                        let (rt, w, h) = match e.kind {
                            Kind::Buffalo => (&self.buffalo, BUF_W, BUF_H),
                            Kind::Croc => (&self.croc, CROC_W, CROC_H),
                            Kind::Rhino => (&self.rhino, RHINO_W, RHINO_H),
                            Kind::Zebra => (&self.zebra, ZEB_W * e.scale, ZEB_H * e.scale),
                            Kind::Goat => (&self.goat, GOAT_W * e.scale, GOAT_H * e.scale),
                            Kind::Bear => (&self.bear, BEAR_W, BEAR_H),
                            _ => (&self.cows[e.variant], COW_W, COW_H),
                        };
                        let (w, h) = (w * ANIMAL_SCALE, h * ANIMAL_SCALE);
                        // Zebras trot: a quick bounce in the stride.
                        let rot = if matches!(e.kind, Kind::Zebra | Kind::Goat) && matches!(state, CowState::Crossing) { rot + (e.phase * 2.2).sin() * 0.06 } else { rot };
                        draw_sprite(rt, s + SHADOW_OFFSET * 0.8, w, h, rot, alpha(BLACK, SHADOW_ALPHA));
                        draw_sprite(rt, s, w, h, rot, WHITE);
                        if e.kind == Kind::Croc && matches!(state, CowState::Standing(_)) && (time * 1.5 + e.phase).sin() > 0.75 {
                            // Jaws open: a pale wedge at the snout.
                            let (sn, cs) = rot.sin_cos();
                            let tip = vec2(s.x + sn * h * 0.5, s.y - cs * h * 0.5);
                            fill_convex(&[tip, tip + vec2(cs * 9.0 - sn * 14.0, sn * 9.0 + cs * 14.0), tip + vec2(-cs * 9.0 - sn * 14.0, -sn * 9.0 + cs * 14.0)], Color::from_hex(0xe8d0c0));
                        }
                        if e.fire > 0.0 {
                            let flicker = 0.8 + 0.2 * (time * 41.0 + e.phase).sin();
                            soft_ellipse(s.x, s.y, 26.0 * flicker, 30.0 * flicker, Color::new(1.0, 0.5, 0.1, 0.25), 3);
                        }
                    }
                    Behaviour::Ped(state) if e.kind == Kind::Snake => {
                        let heading = if e.dir > 0.0 { std::f32::consts::FRAC_PI_2 } else { -std::f32::consts::FRAC_PI_2 } + ra;
                        let wig = if matches!(state, PedState::Crossing) { (e.phase * 2.5).sin() * 0.2 } else { 0.0 };
                        draw_sprite(&self.snake, s, SNAKE_W, SNAKE_H, heading + wig, WHITE);
                    }
                    Behaviour::Ped(state) => {
                        let heading = if e.dir > 0.0 { 0.0 } else { std::f32::consts::PI } + ra;
                        match state {
                            PedState::Waiting(_) => draw_person(s.x, s.y, heading, (time * 2.0).sin() * 0.3, e.shirt, e.skin, e.scale),
                            PedState::Crossing => draw_person(s.x, s.y, heading, e.phase * 1.6 * e.panic, e.shirt, e.skin, e.scale),
                            PedState::Pausing(_) => draw_person(s.x, s.y, heading, 0.4, e.shirt, e.skin, e.scale),
                            PedState::Flung(f) => draw_person_flung(s.x, s.y, f.rot, e.shirt, e.skin, e.scale),
                            PedState::Dazed(_) => draw_person_dazed(s.x, s.y, time, e.shirt, e.skin, e.scale),
                        }
                    }
                    Behaviour::Gunman { state, .. } => {
                        if let Some(f) = &e.flung {
                            draw_person_flung(s.x, s.y, f.rot, e.shirt, e.skin, 1.0);
                        } else if e.wrecked {
                            draw_person_dazed(s.x, s.y, time, e.shirt, e.skin, 1.0);
                        } else {
                            let heading = match state {
                                GunState::Fleeing => if e.dir > 0.0 { std::f32::consts::PI } else { 0.0 },
                                _ => std::f32::consts::FRAC_PI_2, // facing down the road toward the car
                            };
                            let phase = if matches!(state, GunState::Fleeing) { e.phase } else { 0.2 };
                            draw_person(s.x, s.y, heading, phase, e.shirt, e.skin, 1.0);
                            if !matches!(state, GunState::Fleeing) {
                                // The gun, held across the body pointing down the road.
                                draw_line(s.x - 4.0, s.y - 2.0, s.x - 2.0, s.y + 14.0, 2.5, Color::from_hex(0x111));
                                draw_line(s.x - 2.0, s.y + 14.0, s.x - 1.0, s.y + 18.0, 1.5, Color::from_hex(0x333));
                            }
                        }
                    }
                    Behaviour::Tuk { horn, .. } if e.kind == Kind::Tourist => {
                        draw_vehicle(&self.tourists[e.variant], e, s, TOUR_W, TOUR_H, time);
                        if *horn > 0.0 && e.fire <= 0.0 && !e.wrecked {
                            horn_rings(s, TOUR_H, *horn, time);
                        }
                    }
                    Behaviour::Tuk { horn, .. } if e.kind == Kind::Tricycle => {
                        draw_vehicle(&self.tricycle, e, s, TRI_W, TRI_H, time);
                        if *horn > 0.0 && e.fire <= 0.0 && !e.wrecked {
                            horn_rings(s, TRI_H, *horn, time);
                        }
                    }
                    Behaviour::Tuk { horn, .. } => {
                        if e.kind == Kind::Scooter {
                            draw_vehicle(&self.scooters[e.variant], e, s, SCOOT_W, SCOOT_H, time);
                            if *horn > 0.0 && e.fire <= 0.0 && !e.wrecked {
                                horn_rings(s, SCOOT_H, *horn, time);
                            }
                        } else {
                            draw_vehicle(&self.tuks[e.variant], e, s, TUK_W, TUK_H, time);
                            if *horn > 0.0 && e.fire <= 0.0 && !e.wrecked {
                                horn_rings(s, TUK_H, *horn, time);
                            }
                        }
                    }
                    Behaviour::Taxi { horn, state, .. } => {
                        draw_vehicle(&self.taxis[e.variant], e, s, TAXI_W, TAXI_H, time);
                        if *horn > 0.0 && e.fire <= 0.0 && !e.wrecked {
                            horn_rings(s, TAXI_H, *horn, time);
                        }
                        // Hazard lights while pulling over and stopped.
                        if matches!(state, TaxiState::Pulling | TaxiState::Stopped(_)) && (time * 6.0).sin() > 0.0 {
                            for (dx, dy) in [(-18.0, -40.0), (18.0, -40.0), (-18.0, 40.0), (18.0, 40.0)] {
                                draw_circle(s.x + dx, s.y + dy, 3.5, Color::from_hex(0xffb020));
                            }
                        }
                    }
                    Behaviour::Bus { .. } if e.kind == Kind::Plough => {
                        draw_vehicle(&self.plough, e, s, PLOUGH_W, PLOUGH_H, time);
                        if e.fire <= 0.0 && !e.wrecked && (time * 5.0 + e.phase).sin() > 0.0 {
                            let (bx, by) = (s.x, s.y - PLOUGH_H * 0.5 + 48.0);
                            draw_circle(bx, by, 4.0, Color::from_hex(0xffb020));
                            draw_circle(bx, by, 9.0, alpha(Color::from_hex(0xffb020), 0.3));
                        }
                    }
                    Behaviour::Bus { .. } => {
                        draw_vehicle(&self.buses[e.variant], e, s, BUS_W, BUS_H, time);
                    }
                    Behaviour::Bullet { vel, .. } => {
                        let d = vel.normalize_or_zero();
                        draw_line(s.x, s.y, s.x - d.x * 14.0, s.y + d.y * 14.0, 2.0, Color::new(1.0, 0.9, 0.5, 0.9));
                    }
                }
            }
        }
    }

    /// A static picture of a kind, for menus and legends.
    pub fn draw_icon(&self, kind: Kind, s: Vec2, scale: f32, shirt: Color, skin: Color) {
        let sh = |rt: &RenderTarget, w: f32, h: f32, rot: f32| {
            draw_sprite(rt, s + SHADOW_OFFSET * 0.6, w * scale, h * scale, rot, alpha(BLACK, SHADOW_ALPHA));
            draw_sprite(rt, s, w * scale, h * scale, rot, WHITE);
        };
        match kind {
            Kind::Cow => sh(&self.cows[0], COW_W, COW_H, std::f32::consts::FRAC_PI_2),
            Kind::Tuk => sh(&self.tuks[0], TUK_W, TUK_H, 0.0),
            Kind::Garbage => draw_sprite(&self.garbage[0], s, GARB_W * scale * 0.6, GARB_H * scale * 0.6, 0.0, WHITE),
            Kind::Ped => {
                draw_person(s.x - 10.0 * scale, s.y, 0.0, 0.0, shirt, skin, scale);
                draw_person(s.x + 10.0 * scale, s.y + 4.0, 0.0, 2.0, skin, shirt, scale * 0.9);
            }
            Kind::Rhino => sh(&self.rhino, RHINO_W, RHINO_H, std::f32::consts::FRAC_PI_2),
            Kind::Zebra => sh(&self.zebra, ZEB_W, ZEB_H, std::f32::consts::FRAC_PI_2),
            Kind::Taxi => sh(&self.taxis[0], TAXI_W, TAXI_H, 0.0),
            Kind::Bus => sh(&self.buses[0], BUS_W * 0.6, BUS_H * 0.6, 0.0),
            Kind::Barricade => {
                draw_sprite(&self.barricade, s, BAR_W * scale, BAR_H * scale, 0.0, WHITE);
                soft_ellipse(s.x, s.y - 4.0 * scale, 20.0 * scale, 16.0 * scale, Color::new(1.0, 0.5, 0.1, 0.35), 2);
            }
            Kind::Pipe => {
                soft_ellipse(s.x + 10.0 * scale, s.y, 22.0 * scale, 14.0 * scale, Color::new(0.2, 0.26, 0.34, 0.5), 2);
                draw_sprite(&self.pipe, s - vec2(10.0 * scale, 0.0), PIPE_W * scale, PIPE_H * scale, 0.0, WHITE);
            }
            Kind::Gunman => {
                draw_person(s.x, s.y, std::f32::consts::FRAC_PI_2, 0.2, Color::from_hex(0x2c2c2c), skin, scale);
                draw_line(s.x - 4.0 * scale, s.y - 2.0, s.x - 2.0, s.y + 12.0 * scale, 2.5, Color::from_hex(0x111));
            }
            Kind::Bullet => {}
            Kind::Scooter => sh(&self.scooters[0], SCOOT_W * 1.3, SCOOT_H * 1.3, 0.0),
            Kind::Buffalo => sh(&self.buffalo, BUF_W, BUF_H, std::f32::consts::FRAC_PI_2),
            Kind::Pothole => draw_sprite(&self.pothole, s, POT_W * scale, POT_H * scale, 0.0, WHITE),
            Kind::Jeepney => sh(&self.jeepneys[0], JEEP_W, JEEP_H, 0.0),
            Kind::Tricycle => sh(&self.tricycle, TRI_W, TRI_H, 0.0),
            Kind::Leak | Kind::Flood => {
                soft_ellipse(s.x, s.y, 24.0 * scale, 12.0 * scale, Color::new(0.33, 0.4, 0.45, 0.8), 2);
                draw_ellipse(s.x - 6.0, s.y - 2.0, 8.0, 2.0, 0.0, alpha(Color::from_hex(0xcfe3ff), 0.4));
            }
            Kind::Ice => draw_sprite(&self.ice, s, ICE_W * scale, ICE_H * scale, 0.0, WHITE),
            Kind::IceSheet => {
                draw_rectangle(s.x - 26.0 * scale, s.y - 10.0 * scale, 52.0 * scale, 20.0 * scale, Color::new(0.72, 0.86, 1.0, 0.75));
                draw_rectangle(s.x - 26.0 * scale, s.y - 12.0 * scale, 52.0 * scale, 3.0 * scale, alpha(WHITE, 0.8));
                draw_rectangle(s.x - 26.0 * scale, s.y + 9.0 * scale, 52.0 * scale, 3.0 * scale, alpha(WHITE, 0.8));
                draw_line(s.x - 12.0 * scale, s.y + 4.0 * scale, s.x + 8.0 * scale, s.y - 4.0 * scale, 1.5, alpha(WHITE, 0.8));
            }
            Kind::Rock => sh(&self.boulders[0], ROCK_W, ROCK_H, 0.3),
            Kind::Goat => sh(&self.goat, GOAT_W, GOAT_H, std::f32::consts::FRAC_PI_2),
            Kind::Bear => sh(&self.bear, BEAR_W, BEAR_H, std::f32::consts::FRAC_PI_2),
            Kind::Tourist => sh(&self.tourists[0], TOUR_W, TOUR_H, 0.0),
            Kind::Plough => sh(&self.plough, PLOUGH_W, PLOUGH_H, 0.0),
            Kind::Croc => sh(&self.croc, CROC_W, CROC_H, std::f32::consts::FRAC_PI_2),
            Kind::Snake => sh(&self.snake, SNAKE_W, SNAKE_H, std::f32::consts::FRAC_PI_2),
            Kind::LumberTruck => sh(&self.truck, TRUCK_W * 0.6, TRUCK_H * 0.6, 0.0),
            Kind::Log => sh(&self.log, LOG_W * 0.7, LOG_H * 0.7, 0.0),
            Kind::Wire => {
                draw_circle(s.x - 14.0 * scale, s.y - 6.0, 4.0, Color::from_hex(0x3f3b36));
                draw_line(s.x - 14.0 * scale, s.y - 6.0, s.x + 14.0 * scale, s.y + 6.0, 2.2, Color::from_hex(0x1c1a18));
                draw_circle(s.x + 14.0 * scale, s.y + 6.0, 4.0, Color::new(0.7, 0.9, 1.0, 0.8));
            }
        }
    }
}


/// Fields a vehicle collision needs, so the borrow checker is happy while
/// the behaviour enum is also borrowed.
struct VehFields<'a> {
    pos: &'a mut Vec2,
    rot: &'a mut f32,
    flung: &'a mut Option<Fling>,
    passed: &'a mut bool,
    wrecked: bool,
    kind: Kind,
}

fn e_fields<'a>(pos: &'a mut Vec2, rot: &'a mut f32, flung: &'a mut Option<Fling>, passed: &'a mut bool, wrecked: bool, kind: Kind) -> VehFields<'a> {
    VehFields { pos, rot, flung, passed, wrecked, kind }
}

/// Shared car-versus-vehicle resolution for tuk tuks and taxis. `launchable`
/// says whether the shield throws it or shoves it. `light` marks something
/// far lighter than the car (a scooter): a hit knocks it flying and the car
/// loses little speed.
#[allow(clippy::too_many_arguments)]
fn vehicle_collision(
    v: VehFields,
    speed_kmh: &mut f32,
    target_x: &mut f32,
    horn: &mut f32,
    hit_cd: &mut f32,
    vhw: f32,
    vhh: f32,
    rear_dmg: f32,
    side_dmg: f32,
    launchable: bool,
    light: bool,
    car: &mut Car,
    cc: Vec2,
    hw: f32,
    hh: f32,
    factor: f32,
    fx: &WeaponFx,
    particles: &mut Particles,
    rng: &mut Rng,
) -> Option<HitEvent> {
    let ox = (hw + vhw) - (v.pos.x - cc.x).abs();
    let oy = (hh + vhh) - (v.pos.y - cc.y).abs();
    if ox <= 0.0 || oy <= 0.0 {
        return None;
    }
    let sign = if v.pos.x >= cc.x { 1.0 } else { -1.0 };
    if fx.shield && v.flung.is_none() && !v.wrecked {
        *hit_cd = 1.0;
        *horn = 1.2;
        *v.passed = true;
        if launchable {
            v.pos.x += sign * (ox + 4.0);
            *v.flung = Some(Fling::launched(vec2(sign * 3.0, 0.8), 720.0 + car.speed * 2.5, sign * rng.range(5.0, 9.0)));
            dust(particles, *v.pos, rng, 10);
            return Some(HitEvent { kind: v.kind, pos: *v.pos, label: "LAUNCHED!", score: 120, shake: 5.0 });
        } else {
            v.pos.x += sign * (ox + 10.0);
            *target_x = (v.pos.x + sign * LANE_W * 0.9).clamp(ROAD_X + 24.0, ROAD_X + ROAD_W - 24.0);
            *v.rot = sign * 0.4;
            *speed_kmh = (*speed_kmh - 15.0).max(15.0);
            dust(particles, *v.pos, rng, 8);
            return Some(HitEvent { kind: v.kind, pos: *v.pos, label: "SHOVED!", score: 80, shake: 5.0 });
        }
    }
    if v.flung.is_some() {
        return None;
    }
    *hit_cd = 0.45;
    *horn = 1.0;
    if oy < ox {
        if car.y < v.pos.y && light {
            // Knocked flying; the car barely slows.
            *hit_cd = 1.0;
            *v.passed = true;
            car.apply_damage(rear_dmg * factor);
            car.speed *= 0.88;
            v.pos.y += oy;
            *v.flung = Some(Fling::launched(vec2(sign * 1.2, 1.0), 380.0 + car.speed * 2.0, sign * rng.range(4.0, 8.0)));
            dust(particles, *v.pos, rng, 8);
            Some(HitEvent { kind: v.kind, pos: *v.pos, label: "TUK TUK!", score: -60, shake: 7.0 })
        } else if car.y < v.pos.y {
            let rel = (car.speed - *speed_kmh).max(0.0);
            car.apply_damage(rear_dmg * (rel / 70.0).clamp(0.2, 1.4));
            car.speed = (*speed_kmh * 0.9).min(car.speed);
            *speed_kmh = (*speed_kmh + 6.0).min(85.0);
            v.pos.y += oy;
            Some(HitEvent { kind: v.kind, pos: *v.pos, label: "TUK TUK!", score: -60, shake: 14.0 })
        } else {
            car.apply_damage(0.03);
            car.speed += 4.0;
            v.pos.y -= oy;
            *speed_kmh *= 0.7;
            Some(HitEvent { kind: v.kind, pos: *v.pos, label: "BUMPED", score: -20, shake: 6.0 })
        }
    } else if light {
        // The scooter is the one that gets pushed about.
        car.apply_damage(side_dmg * factor);
        car.x -= sign * ox * 0.15;
        car.lat_vel = -sign * 50.0;
        v.pos.x += sign * ox * 0.85;
        *v.rot = sign * 0.3;
        *target_x = (v.pos.x + sign * 60.0).clamp(ROAD_X + 20.0, ROAD_X + ROAD_W - 20.0);
        Some(HitEvent { kind: v.kind, pos: *v.pos, label: "SCRAPE", score: -15, shake: 4.0 })
    } else {
        car.apply_damage(side_dmg * factor);
        car.x -= sign * ox * 0.5;
        car.lat_vel = -sign * 160.0;
        v.pos.x += sign * ox * 0.5;
        *target_x = (v.pos.x + sign * 45.0).clamp(ROAD_X + 20.0, ROAD_X + ROAD_W - 20.0);
        Some(HitEvent { kind: v.kind, pos: *v.pos, label: "SCRAPE", score: -30, shake: 9.0 })
    }
}

fn drive_toward(pos: &mut Vec2, vel: &mut Vec2, rot: &mut f32, desired_kmh: f32, target_x: f32, accel: f32, lat_max: f32, dt: f32) {
    let v = vel.y / PX_PER_KMH;
    let nv = approach(v, desired_kmh, accel * dt);
    vel.y = nv * PX_PER_KMH;
    let dx = target_x - pos.x;
    vel.x = dx.clamp(-1.0, 1.0) * (dx.abs() * 3.0).min(lat_max);
    *pos += *vel * dt;
    *rot = approach(*rot, vel.x / lat_max * 0.18, 1.5 * dt);
}

/// Driverless and alight: coast to the kerb and stop.
fn coast_to_kerb(pos: &mut Vec2, vel: &mut Vec2, rot: &mut f32, wrecked: &mut bool, speed_kmh: &mut f32, target_x: &mut f32, dt: f32) {
    let side = if pos.x > ROAD_X + ROAD_W / 2.0 { 1.0 } else { -1.0 };
    *target_x = if side > 0.0 { ROAD_X + ROAD_W - 22.0 } else { ROAD_X + 22.0 };
    *speed_kmh = approach(*speed_kmh, 0.0, 30.0 * dt);
    let v = vel.y / PX_PER_KMH;
    vel.y = approach(v, *speed_kmh, 40.0 * dt) * PX_PER_KMH;
    let dx = *target_x - pos.x;
    vel.x = dx.clamp(-1.0, 1.0) * (dx.abs() * 3.0).min(110.0);
    *pos += *vel * dt;
    *rot = approach(*rot, vel.x / 110.0 * 0.3, 1.5 * dt);
    if *speed_kmh <= 0.1 && dx.abs() < 4.0 {
        *wrecked = true;
        *vel = Vec2::ZERO;
    }
}

fn make_person(rng: &mut Rng, pos: Vec2, dir: f32, th: &Theme) -> Entity {
    Entity {
        kind: Kind::Ped,
        pos,
        vel: vec2(dir * 100.0, 0.0),
        dir,
        stop_x: if dir > 0.0 { ROAD_X + ROAD_W + 60.0 } else { ROAD_X - 60.0 },
        behaviour: Behaviour::Ped(PedState::Crossing),
        variant: 0,
        phase: rng.range(0.0, 6.28),
        hit: false,
        passed: true,
        shirt: *rng.pick(&th.cloth),
        skin: *rng.pick(&th.skin),
        scale: 0.95,
        rot: 0.0,
        fire: 0.0,
        flung: None,
        wrecked: false,
        seen: true,
        boarding: false,
        panic: 1.0,
        dead: false,
        plan_follow: None,
    }
}

fn draw_vehicle(rt: &RenderTarget, e: &Entity, s: Vec2, w: f32, h: f32, time: f32) {
    let ra = crate::curve::angle(e.pos.y);
    let burnt = e.fire > BURNOUT;
    let tint = if burnt { Color::new(0.22, 0.2, 0.19, 1.0) } else if e.fire > 0.0 { Color::new(0.75, 0.6, 0.5, 1.0) } else { WHITE };
    let lift = e.flung.as_ref().map(|f| (f.t / f.duration * std::f32::consts::PI).sin() * 26.0).unwrap_or(0.0);
    draw_sprite(rt, s + SHADOW_OFFSET * (0.9 + lift * 0.06), w, h, e.rot + ra, alpha(BLACK, SHADOW_ALPHA));
    draw_sprite(rt, s - vec2(0.0, lift), w * (1.0 + lift * 0.01), h * (1.0 + lift * 0.01), e.rot + ra, tint);
    if e.fire > 0.0 && !burnt {
        let flicker = 0.8 + 0.2 * (time * 37.0 + e.phase).sin();
        soft_ellipse(s.x, s.y, w * 0.9 * flicker, h * 0.6 * flicker, Color::new(1.0, 0.5, 0.1, 0.25), 3);
    }
}

fn horn_rings(s: Vec2, h: f32, horn: f32, time: f32) {
    let a = (horn * 2.0).min(1.0);
    for i in 0..2 {
        let rr = 8.0 + i as f32 * 6.0 + (time * 20.0).sin() * 1.0;
        draw_circle_lines(s.x, s.y - h * 0.5 - 6.0, rr, 1.5, alpha(Color::from_hex(0xfff2b0), a * (0.8 - i as f32 * 0.3)));
    }
}

fn draw_sprite(rt: &RenderTarget, s: Vec2, w: f32, h: f32, rot: f32, tint: Color) {
    draw_texture_ex(
        &rt.texture,
        s.x - w / 2.0,
        s.y - h / 2.0,
        tint,
        DrawTextureParams { dest_size: Some(vec2(w, h)), rotation: rot, flip_y: RT_FLIP, ..Default::default() },
    );
}

pub fn circle_box(c: Vec2, r: f32, bc: Vec2, hw: f32, hh: f32) -> bool {
    let dx = ((c.x - bc.x).abs() - hw).max(0.0);
    let dy = ((c.y - bc.y).abs() - hh).max(0.0);
    dx * dx + dy * dy < r * r
}

pub fn debris(particles: &mut Particles, pos: Vec2, forward_px: f32, rng: &mut Rng, cols: &[Color]) {
    for _ in 0..16 {
        let c = *rng.pick(cols);
        particles.spawn(Particle {
            pos: pos + vec2(rng.gauss() * 8.0, rng.gauss() * 8.0),
            vel: vec2(rng.gauss() * 220.0, forward_px * rng.range(0.2, 0.7) + rng.gauss() * 120.0),
            life: rng.range(0.4, 1.1),
            max_life: 1.1,
            size0: rng.range(2.0, 4.5),
            size1: 1.0,
            c0: c,
            c1: alpha(c, 0.0),
            drag: 2.5,
        additive: false,
        });
    }
}

pub fn embers(particles: &mut Particles, pos: Vec2, rng: &mut Rng, n: i32) {
    for _ in 0..n {
        let hot = rng.chance(0.6);
        particles.spawn(Particle {
            pos: pos + vec2(rng.gauss() * 10.0, rng.gauss() * 8.0),
            vel: vec2(rng.gauss() * 120.0, rng.range(40.0, 160.0)),
            life: rng.range(0.5, 1.3),
            max_life: 1.3,
            size0: if hot { 3.0 } else { 6.0 },
            size1: if hot { 1.0 } else { 24.0 },
            c0: if hot { Color::new(1.0, 0.7, 0.2, 0.95) } else { Color::new(0.2, 0.2, 0.2, 0.6) },
            c1: if hot { Color::new(1.0, 0.2, 0.0, 0.0) } else { Color::new(0.1, 0.1, 0.1, 0.0) },
            drag: 1.2,
        additive: false,
        });
    }
}

pub fn dust(particles: &mut Particles, pos: Vec2, rng: &mut Rng, n: i32) {
    for _ in 0..n {
        particles.spawn(Particle {
            pos: pos + vec2(rng.gauss() * 10.0, rng.gauss() * 10.0),
            vel: vec2(rng.gauss() * 90.0, rng.gauss() * 90.0),
            life: rng.range(0.5, 1.0),
            max_life: 1.0,
            size0: 6.0,
            size1: 26.0,
            c0: Color::new(0.75, 0.65, 0.45, 0.55),
            c1: Color::new(0.75, 0.65, 0.45, 0.0),
            drag: 2.0,
        additive: false,
        });
    }
}

// ---------------------------------------------------------------------------
// Sprites
// ---------------------------------------------------------------------------

/// Top-down cow, head at the top. Variants: white with brown patches, brown, black-and-white.
fn bake_cow(variant: usize) -> RenderTarget {
    sprites::bake(COW_W, COW_H, 3.0, move || {
        let mut r = Rng::new(900 + variant as u64);
        let (base, patch) = match variant {
            0 => (Color::from_hex(0xf0ebe0), Color::from_hex(0x8a5a3a)),
            1 => (Color::from_hex(0x9a6a44), Color::from_hex(0x6a4428)),
            _ => (Color::from_hex(0xf2f0ea), Color::from_hex(0x2a2a2e)),
        };
        let (cx, cy) = (COW_W / 2.0, 34.0);
        draw_ellipse(cx, cy, 11.0, 23.0, 0.0, shade(base, 0.8));
        draw_ellipse(cx, cy - 12.0, 13.0, 9.0, 0.0, shade(base, 0.8));
        draw_ellipse(cx, cy + 13.0, 12.5, 8.5, 0.0, shade(base, 0.8));
        draw_ellipse(cx - 0.5, cy - 1.0, 9.8, 21.5, 0.0, base);
        draw_ellipse(cx - 0.5, cy - 12.5, 11.5, 7.5, 0.0, base);
        draw_ellipse(cx - 0.5, cy + 12.5, 11.0, 7.0, 0.0, base);
        for _ in 0..r.range_i(2, 5) {
            draw_ellipse(cx + r.gauss() * 8.0, cy + r.gauss() * 13.0, r.range(4.0, 8.0), r.range(3.0, 7.0), r.range(0.0, 3.0), patch);
        }
        draw_ellipse(cx, cy - 9.0, 7.5, 6.5, 0.0, shade(base, 1.08));
        draw_line(cx, cy - 4.0, cx, cy + 18.0, 1.2, alpha(shade(base, 0.6), 0.5));
        draw_line(cx, cy + 20.0, cx + 3.0, cy + 26.0, 1.6, shade(base, 0.8));
        draw_circle(cx + 3.5, cy + 26.5, 1.8, patch);
        draw_circle(cx, 12.0, 8.0, shade(base, 0.9));
        draw_circle(cx, 11.0, 7.0, base);
        draw_ellipse(cx, 7.0, 5.0, 3.5, 0.0, Color::from_hex(0xd9a3a0));
        draw_circle(cx - 2.0, 6.5, 0.8, Color::from_hex(0x333));
        draw_circle(cx + 2.0, 6.5, 0.8, Color::from_hex(0x333));
        draw_ellipse(cx - 9.0, 13.0, 4.0, 2.2, 0.5, shade(base, 0.85));
        draw_ellipse(cx + 9.0, 13.0, 4.0, 2.2, -0.5, shade(base, 0.85));
        draw_line(cx - 5.0, 8.0, cx - 10.0, 2.5, 2.4, Color::from_hex(0xe8dcc0));
        draw_line(cx + 5.0, 8.0, cx + 10.0, 2.5, 2.4, Color::from_hex(0xe8dcc0));
        draw_circle(cx - 10.0, 2.5, 1.2, Color::from_hex(0xe8dcc0));
        draw_circle(cx + 10.0, 2.5, 1.2, Color::from_hex(0xe8dcc0));
        draw_circle(cx - 4.0, 11.0, 1.1, Color::from_hex(0x222));
        draw_circle(cx + 4.0, 11.0, 1.1, Color::from_hex(0x222));
    })
}

/// Top-down auto rickshaw, front at the top.
fn bake_tuk(variant: usize) -> RenderTarget {
    sprites::bake(TUK_W, TUK_H, 3.0, move || {
        let (body, roof) = match variant {
            0 => (Color::from_hex(0x1f7a3a), Color::from_hex(0xf2c230)),
            1 => (Color::from_hex(0x222226), Color::from_hex(0xf2c230)),
            _ => (Color::from_hex(0x1e4ea3), Color::from_hex(0xf5f0e6)),
        };
        let cx = TUK_W / 2.0;
        rrect(cx - 3.0, 2.0, 6.0, 9.0, 2.0, Color::from_hex(0x1b1b1e));
        rrect(1.0, 42.0, 6.0, 10.0, 2.0, Color::from_hex(0x1b1b1e));
        rrect(TUK_W - 7.0, 42.0, 6.0, 10.0, 2.0, Color::from_hex(0x1b1b1e));
        rrect(4.0, 6.0, TUK_W - 8.0, 46.0, 5.0, shade(body, 0.75));
        rrect(5.5, 7.5, TUK_W - 11.0, 43.0, 4.0, body);
        draw_circle(cx, 9.0, 2.6, Color::from_hex(0xfff2b0));
        draw_line(cx - 7.0, 13.0, cx + 7.0, 13.0, 1.5, Color::from_hex(0x333));
        draw_circle(cx, 18.0, 3.4, Color::from_hex(0x8d5a3b));
        draw_circle(cx, 17.2, 2.8, Color::from_hex(0x1a1410));
        rrect(3.0, 21.0, TUK_W - 6.0, 32.0, 6.0, shade(roof, 0.7));
        rrect(4.5, 22.5, TUK_W - 9.0, 29.0, 5.0, roof);
        for i in 0..3 {
            let y = 28.0 + i as f32 * 8.0;
            draw_line(5.0, y, TUK_W - 5.0, y, 1.0, alpha(shade(roof, 0.6), 0.6));
        }
        draw_line(cx, 23.0, cx, 51.0, 1.0, alpha(WHITE, 0.25));
        draw_circle(cx, 52.0, 4.0, Color::from_hex(0x1b1b1e));
        draw_circle(cx, 52.0, 1.6, Color::from_hex(0x444));
        draw_rectangle(TUK_W - 7.0, 14.0, 3.0, 4.0, Color::from_hex(0x111));
    })
}

/// White minibus taxi with a coloured stripe, roof rack and a destination board.
fn bake_taxi(variant: usize) -> RenderTarget {
    sprites::bake(TAXI_W, TAXI_H, 3.0, move || {
        let stripe = match variant {
            0 => Color::from_hex(0xd9302b),
            1 => Color::from_hex(0x1e4ea3),
            _ => Color::from_hex(0x1f8a3a),
        };
        let white = Color::from_hex(0xf2f2ee);
        let cx = TAXI_W / 2.0;
        for (wx, wy) in [(1.0, 12.0), (TAXI_W - 7.0, 12.0), (1.0, 64.0), (TAXI_W - 7.0, 64.0)] {
            rrect(wx, wy, 6.0, 13.0, 2.0, Color::from_hex(0x1b1b1e));
        }
        rrect(4.0, 2.0, TAXI_W - 8.0, TAXI_H - 4.0, 7.0, shade(white, 0.7));
        rrect(5.5, 3.5, TAXI_W - 11.0, TAXI_H - 7.0, 6.0, white);
        // Windscreen and side windows.
        quad([vec2(9.0, 9.0), vec2(TAXI_W - 9.0, 9.0), vec2(TAXI_W - 7.0, 22.0), vec2(7.0, 22.0)], Color::from_hex(0x27394b));
        draw_line(11.0, 11.0, 18.0, 20.0, 1.2, alpha(WHITE, 0.3));
        for y in [28.0, 42.0, 56.0] {
            draw_rectangle(5.5, y, 3.0, 11.0, Color::from_hex(0x27394b));
            draw_rectangle(TAXI_W - 8.5, y, 3.0, 11.0, Color::from_hex(0x27394b));
        }
        // Roof rack with a bundle.
        draw_rectangle_lines(11.0, 30.0, TAXI_W - 22.0, 40.0, 1.5, Color::from_hex(0x7a7a7e));
        for i in 0..3 {
            draw_line(11.0, 38.0 + i as f32 * 10.0, TAXI_W - 11.0, 38.0 + i as f32 * 10.0, 1.0, Color::from_hex(0x7a7a7e));
        }
        rrect(14.0, 44.0, TAXI_W - 28.0, 16.0, 3.0, Color::from_hex(0x2f6fbf));
        draw_line(14.0, 52.0, TAXI_W - 14.0, 52.0, 1.0, alpha(BLACK, 0.3));
        // Stripe down both sides and a rear door line.
        draw_rectangle(5.5, 24.0, 2.5, TAXI_H - 32.0, stripe);
        draw_rectangle(TAXI_W - 8.0, 24.0, 2.5, TAXI_H - 32.0, stripe);
        draw_line(8.0, 72.0, TAXI_W - 8.0, 72.0, 1.0, alpha(BLACK, 0.25));
        // Lights.
        for lx in [8.0, TAXI_W - 16.0] {
            rrect(lx, 4.0, 8.0, 4.0, 1.5, Color::from_hex(0xfff2b0));
            rrect(lx, TAXI_H - 8.0, 8.0, 4.0, 1.5, Color::from_hex(0xc0241e));
        }
        // Mirrors and a little destination board.
        rrect(0.5, 20.0, 5.0, 4.0, 1.5, Color::from_hex(0x2e2e33));
        rrect(TAXI_W - 5.5, 20.0, 5.0, 4.0, 1.5, Color::from_hex(0x2e2e33));
        rrect(cx - 8.0, 10.0, 16.0, 4.0, 1.0, Color::from_hex(0xf2c230));
    })
}

/// A long, tired bus with a painted livery and rust.
fn bake_bus(variant: usize) -> RenderTarget {
    sprites::bake(BUS_W, BUS_H, 3.0, move || {
        let mut r = Rng::new(1200 + variant as u64);
        let body = match variant {
            0 => Color::from_hex(0x2f6fbf),
            1 => Color::from_hex(0xe06a2e),
            _ => Color::from_hex(0x2f8f5a),
        };
        let cx = BUS_W / 2.0;
        for (wx, wy) in [(1.0, 22.0), (BUS_W - 8.0, 22.0), (1.0, 112.0), (BUS_W - 8.0, 112.0), (1.0, 128.0), (BUS_W - 8.0, 128.0)] {
            rrect(wx, wy, 7.0, 16.0, 2.0, Color::from_hex(0x1b1b1e));
        }
        rrect(4.0, 2.0, BUS_W - 8.0, BUS_H - 4.0, 6.0, shade(body, 0.65));
        rrect(5.5, 3.5, BUS_W - 11.0, BUS_H - 7.0, 5.0, body);
        rrect(9.0, 7.0, BUS_W - 18.0, BUS_H - 14.0, 4.0, shade(body, 1.08));
        // Cream band along the sides.
        draw_rectangle(5.5, 30.0, 3.0, BUS_H - 44.0, Color::from_hex(0xf0e2c0));
        draw_rectangle(BUS_W - 8.5, 30.0, 3.0, BUS_H - 44.0, Color::from_hex(0xf0e2c0));
        // Windscreen and roof hatches.
        quad([vec2(10.0, 8.0), vec2(BUS_W - 10.0, 8.0), vec2(BUS_W - 8.0, 26.0), vec2(8.0, 26.0)], Color::from_hex(0x27394b));
        draw_line(12.0, 10.0, 22.0, 24.0, 1.3, alpha(WHITE, 0.3));
        for i in 0..4 {
            rrect(cx - 9.0, 40.0 + i as f32 * 26.0, 18.0, 12.0, 2.0, shade(body, 0.8));
            draw_rectangle_lines(cx - 9.0, 40.0 + i as f32 * 26.0, 18.0, 12.0, 1.0, shade(body, 0.55));
        }
        // Luggage on top and rust.
        rrect(cx - 14.0, 100.0, 28.0, 30.0, 3.0, Color::from_hex(0x8a6a3c));
        draw_line(cx - 14.0, 115.0, cx + 14.0, 115.0, 1.0, alpha(BLACK, 0.3));
        for _ in 0..6 {
            soft_ellipse(r.range(10.0, BUS_W - 10.0), r.range(10.0, BUS_H - 10.0), r.range(3.0, 7.0), r.range(2.0, 4.0), Color::new(0.5, 0.25, 0.1, 0.5), 2);
        }
        for lx in [9.0, BUS_W - 17.0] {
            rrect(lx, 3.0, 8.0, 4.0, 1.5, Color::from_hex(0xfff2b0));
            rrect(lx, BUS_H - 8.0, 8.0, 4.0, 1.5, Color::from_hex(0xc0241e));
        }
        rrect(cx - 10.0, 9.0, 20.0, 5.0, 1.0, Color::from_hex(0xf5f0e6));
    })
}

/// A jeepney: long stainless bonnet with a chrome grille and big round
/// lamps, a row of horns and mirrors, an open-sided passenger body under a
/// long bright roof with a rack, murals down the flanks, and a rear step.
fn bake_jeepney(variant: usize) -> RenderTarget {
    sprites::bake(JEEP_W, JEEP_H, 3.0, move || {
        let mut r = Rng::new(1500 + variant as u64);
        let paint = match variant {
            0 => Color::from_hex(0xd9302b),
            1 => Color::from_hex(0x1e4ea3),
            _ => Color::from_hex(0x2f8f5a),
        };
        let steel = Color::from_hex(0xd0d4da);
        let steel_dark = Color::from_hex(0x9aa0a8);
        let chrome = Color::from_hex(0xf2f4f8);
        let cx = JEEP_W / 2.0;
        // Wheels: front pair under the bonnet, rear pair under the body.
        for (wx, wy) in [(0.5, 26.0), (JEEP_W - 6.5, 26.0), (0.5, 92.0), (JEEP_W - 6.5, 92.0)] {
            rrect(wx, wy, 6.0, 15.0, 2.0, Color::from_hex(0x1b1b1e));
        }
        // Passenger body: painted flanks, wider than the bonnet, with open window bays.
        rrect(3.0, 44.0, JEEP_W - 6.0, JEEP_H - 48.0, 4.0, shade(paint, 0.6));
        rrect(4.5, 45.5, JEEP_W - 9.0, JEEP_H - 51.0, 3.0, paint);
        for k in 0..5 {
            let y = 54.0 + k as f32 * 12.0;
            draw_rectangle(4.5, y, 4.0, 8.0, Color::from_hex(0x1c2430));
            draw_rectangle(JEEP_W - 8.5, y, 4.0, 8.0, Color::from_hex(0x1c2430));
        }
        // Bonnet: long, narrow, stainless, with ribs and a chrome nose.
        rrect(8.0, 2.0, JEEP_W - 16.0, 40.0, 5.0, steel_dark);
        rrect(9.5, 3.5, JEEP_W - 19.0, 37.0, 4.0, steel);
        for k in 0..3 {
            let x = cx - 6.0 + k as f32 * 6.0;
            draw_line(x, 8.0, x, 36.0, 1.0, steel_dark);
        }
        rrect(10.0, 2.0, JEEP_W - 20.0, 6.0, 2.0, chrome);
        for k in 0..6 {
            draw_line(12.0 + k as f32 * 4.0, 3.0, 12.0 + k as f32 * 4.0, 7.0, 1.0, steel_dark);
        }
        draw_circle(11.0, 7.0, 3.6, Color::from_hex(0x9aa0a8));
        draw_circle(11.0, 7.0, 2.6, Color::from_hex(0xfff6c0));
        draw_circle(JEEP_W - 11.0, 7.0, 3.6, Color::from_hex(0x9aa0a8));
        draw_circle(JEEP_W - 11.0, 7.0, 2.6, Color::from_hex(0xfff6c0));
        // Hood ornament, a row of chrome horns above the windscreen, mirrors on stalks.
        draw_circle(cx, 11.0, 1.8, chrome);
        for k in 0..4 {
            let x = cx - 9.0 + k as f32 * 6.0;
            draw_line(x, 40.0, x + 1.5, 46.0, 2.0, chrome);
            draw_circle(x + 1.5, 46.0, 1.6, chrome);
        }
        draw_line(8.0, 40.0, 1.0, 36.0, 1.5, Color::from_hex(0x333));
        draw_line(JEEP_W - 8.0, 40.0, JEEP_W - 1.0, 36.0, 1.5, Color::from_hex(0x333));
        rrect(0.0, 34.0, 4.0, 4.0, 1.0, chrome);
        rrect(JEEP_W - 4.0, 34.0, 4.0, 4.0, 1.0, chrome);
        // Windscreen with a sun visor strip.
        quad([vec2(9.0, 42.0), vec2(JEEP_W - 9.0, 42.0), vec2(JEEP_W - 7.0, 52.0), vec2(7.0, 52.0)], Color::from_hex(0x27394b));
        draw_rectangle(9.0, 42.0, JEEP_W - 18.0, 3.0, paint);
        draw_line(11.0, 45.0, 16.0, 51.0, 1.2, alpha(WHITE, 0.35));
        // Long roof: stainless with a painted centre band, a rack, and a name board at the back.
        rrect(8.0, 52.0, JEEP_W - 16.0, JEEP_H - 60.0, 3.0, steel_dark);
        rrect(9.5, 53.5, JEEP_W - 19.0, JEEP_H - 63.0, 2.5, steel);
        draw_rectangle(cx - 6.0, 56.0, 12.0, JEEP_H - 68.0, paint);
        draw_rectangle(cx - 1.0, 56.0, 2.0, JEEP_H - 68.0, Color::from_hex(0xf2c230));
        draw_rectangle_lines(11.0, 58.0, JEEP_W - 22.0, JEEP_H - 72.0, 1.5, Color::from_hex(0x7a8088));
        for k in 0..4 {
            let y = 68.0 + k as f32 * 12.0;
            draw_line(11.0, y, JEEP_W - 11.0, y, 1.0, Color::from_hex(0x7a8088));
        }
        // Murals: stars and a heart along the painted band, different per variant.
        for k in 0..3 {
            let y = 64.0 + k as f32 * 16.0;
            let col = *r.pick(&[Color::from_hex(0xf2c230), Color::from_hex(0xf5f0e6), Color::from_hex(0x3fa0a0), Color::from_hex(0xff8c2e)]);
            draw_poly(cx, y, 5, 3.5, 0.0, col);
        }
        // Rear: name board, tail lamps, a step and a spare tyre.
        rrect(cx - 11.0, JEEP_H - 13.0, 22.0, 7.0, 1.0, Color::from_hex(0xf5f0e6));
        rrect(cx - 9.0, JEEP_H - 11.5, 18.0, 4.0, 1.0, paint);
        rrect(6.0, JEEP_H - 6.0, 7.0, 4.0, 1.0, Color::from_hex(0xc0241e));
        rrect(JEEP_W - 13.0, JEEP_H - 6.0, 7.0, 4.0, 1.0, Color::from_hex(0xc0241e));
        draw_rectangle(cx - 8.0, JEEP_H - 3.0, 16.0, 2.5, Color::from_hex(0x333));
        draw_circle(cx, JEEP_H - 22.0, 4.5, Color::from_hex(0x1b1b1e));
        draw_circle(cx, JEEP_H - 22.0, 2.0, Color::from_hex(0x444));
    })
}

/// Motorbike with a sidecar.
fn bake_tricycle() -> RenderTarget {
    sprites::bake(TRI_W, TRI_H, 3.0, || {
        rrect(4.0, 1.0, 5.0, 8.0, 2.0, Color::from_hex(0x1b1b1e));
        rrect(4.0, TRI_H - 9.0, 5.0, 8.0, 2.0, Color::from_hex(0x1b1b1e));
        rrect(TRI_W - 8.0, TRI_H - 11.0, 5.0, 8.0, 2.0, Color::from_hex(0x1b1b1e));
        rrect(3.0, 6.0, 7.0, 32.0, 3.0, Color::from_hex(0x2c2c30));
        draw_line(0.5, 10.0, 13.0, 10.0, 1.5, Color::from_hex(0x333));
        draw_circle(6.5, 16.0, 3.2, Color::from_hex(0xf2c230));
        // Sidecar with a canopy.
        rrect(11.0, 8.0, 17.0, 30.0, 3.0, Color::from_hex(0x1e4ea3));
        rrect(12.5, 9.5, 14.0, 27.0, 2.5, Color::from_hex(0x3a8fd9));
        draw_line(13.0, 20.0, 26.0, 20.0, 1.0, alpha(WHITE, 0.3));
        rrect(11.0, 26.0, 17.0, 12.0, 2.0, Color::from_hex(0xd9302b));
        draw_circle(6.5, 3.0, 2.0, Color::from_hex(0xfff2b0));
    })
}

/// Crocodile, snout at the top: ridged back, four splayed legs, a long tail.
fn bake_croc() -> RenderTarget {
    sprites::bake(CROC_W, CROC_H, 3.0, || {
        let hide = Color::from_hex(0x4f6a3a);
        let dark = Color::from_hex(0x35482a);
        let cx = CROC_W / 2.0;
        // Tail, tapering.
        for i in 0..8 {
            let t = i as f32 / 8.0;
            draw_ellipse(cx + (t * 6.0).sin() * 2.0, 56.0 + t * 26.0, 6.0 * (1.0 - t * 0.8), 5.0, 0.0, shade(hide, 1.0 - t * 0.2));
        }
        // Legs.
        for (lx, ly, sgn) in [(5.0, 26.0, -1.0), (CROC_W - 5.0, 26.0, 1.0), (5.0, 48.0, -1.0), (CROC_W - 5.0, 48.0, 1.0)] {
            draw_ellipse(lx, ly, 5.0, 3.0, 0.5 * sgn, dark);
            draw_circle(lx + sgn * 3.0, ly + 2.0, 2.0, dark);
        }
        // Body and ridges.
        draw_ellipse(cx, 38.0, 11.0, 22.0, 0.0, dark);
        draw_ellipse(cx, 37.0, 9.5, 20.0, 0.0, hide);
        for i in 0..7 {
            let y = 20.0 + i as f32 * 5.5;
            draw_rectangle(cx - 1.5, y, 3.0, 2.5, dark);
            draw_rectangle(cx - 6.0, y + 1.0, 2.0, 2.0, dark);
            draw_rectangle(cx + 4.0, y + 1.0, 2.0, 2.0, dark);
        }
        // Head and snout.
        draw_ellipse(cx, 14.0, 7.5, 9.0, 0.0, hide);
        quad([vec2(cx - 5.0, 10.0), vec2(cx + 5.0, 10.0), vec2(cx + 3.5, 1.0), vec2(cx - 3.5, 1.0)], shade(hide, 0.95));
        draw_circle(cx - 4.0, 12.0, 1.6, Color::from_hex(0xd9c35a));
        draw_circle(cx + 4.0, 12.0, 1.6, Color::from_hex(0xd9c35a));
        draw_circle(cx - 4.0, 12.0, 0.7, Color::from_hex(0x111));
        draw_circle(cx + 4.0, 12.0, 0.7, Color::from_hex(0x111));
        draw_circle(cx - 2.0, 2.5, 0.8, Color::from_hex(0x222));
        draw_circle(cx + 2.0, 2.5, 0.8, Color::from_hex(0x222));
        for i in 0..5 {
            draw_rectangle(cx - 3.0 + i as f32 * 1.5, 4.0, 0.8, 1.6, Color::from_hex(0xf2efe6));
        }
    })
}

/// A snake, head at the top, in an S.
fn bake_snake() -> RenderTarget {
    sprites::bake(SNAKE_W, SNAKE_H, 3.0, || {
        let cx = SNAKE_W / 2.0;
        let skin = Color::from_hex(0x6a8a3a);
        let band = Color::from_hex(0x3a4a1a);
        let mut prev = vec2(cx, 4.0);
        for i in 1..18 {
            let t = i as f32 / 17.0;
            let p = vec2(cx + (t * 9.0).sin() * 3.5, 4.0 + t * (SNAKE_H - 8.0));
            draw_line(prev.x, prev.y, p.x, p.y, 4.5 * (1.0 - t * 0.6) + 1.0, skin);
            if i % 3 == 0 {
                draw_circle(p.x, p.y, 1.6, band);
            }
            prev = p;
        }
        draw_ellipse(cx, 5.0, 3.2, 4.0, 0.0, shade(skin, 0.9));
        draw_circle(cx - 1.5, 4.0, 0.7, Color::from_hex(0x111));
        draw_circle(cx + 1.5, 4.0, 0.7, Color::from_hex(0x111));
        draw_line(cx, 1.5, cx, -1.0, 0.8, Color::from_hex(0xd9302b));
    })
}

/// Lumber truck: cab at the front, a flatbed stacked with logs.
fn bake_truck() -> RenderTarget {
    sprites::bake(TRUCK_W, TRUCK_H, 3.0, || {
        let cab = Color::from_hex(0xd9a93a);
        let cx = TRUCK_W / 2.0;
        for (wx, wy) in [(1.0, 20.0), (TRUCK_W - 8.0, 20.0), (1.0, 110.0), (TRUCK_W - 8.0, 110.0), (1.0, 130.0), (TRUCK_W - 8.0, 130.0)] {
            rrect(wx, wy, 7.0, 16.0, 2.0, Color::from_hex(0x1b1b1e));
        }
        rrect(6.0, 44.0, TRUCK_W - 12.0, TRUCK_H - 48.0, 3.0, Color::from_hex(0x4a4a50));
        rrect(4.0, 2.0, TRUCK_W - 8.0, 44.0, 6.0, shade(cab, 0.65));
        rrect(5.5, 3.5, TRUCK_W - 11.0, 41.0, 5.0, cab);
        quad([vec2(10.0, 10.0), vec2(TRUCK_W - 10.0, 10.0), vec2(TRUCK_W - 8.0, 26.0), vec2(8.0, 26.0)], Color::from_hex(0x27394b));
        draw_line(12.0, 12.0, 22.0, 24.0, 1.2, alpha(WHITE, 0.3));
        rrect(8.0, 3.0, 8.0, 4.0, 1.5, Color::from_hex(0xfff2b0));
        rrect(TRUCK_W - 16.0, 3.0, 8.0, 4.0, 1.5, Color::from_hex(0xfff2b0));
        // Exhaust stack and the logs, stacked and strapped.
        draw_circle(TRUCK_W - 9.0, 40.0, 3.0, Color::from_hex(0x222));
        for (i, x) in [10.0, 21.0, 32.0, 43.0].iter().enumerate() {
            let col = if i % 2 == 0 { Color::from_hex(0x6a4a2a) } else { Color::from_hex(0x7a5a38) };
            rrect(*x, 50.0, 9.0, TRUCK_H - 58.0, 4.0, col);
            draw_rectangle(x + 2.0, 50.0, 2.0, TRUCK_H - 58.0, shade(col, 1.3));
            draw_circle(x + 4.5, TRUCK_H - 8.0, 4.5, Color::from_hex(0xc9a86a));
        }
        for y in [70.0, 110.0, 148.0] {
            draw_rectangle(6.0, y, TRUCK_W - 12.0, 3.0, Color::from_hex(0x2c2c30));
        }
        draw_rectangle(cx - 10.0, TRUCK_H - 4.0, 20.0, 3.0, Color::from_hex(0xc0241e));
    })
}

/// A log lying across the road (axis left-right).
fn bake_log() -> RenderTarget {
    sprites::bake(LOG_W, LOG_H, 3.0, || {
        let wood = Color::from_hex(0x6a4a2a);
        rrect(6.0, 2.0, LOG_W - 12.0, LOG_H - 4.0, 6.0, shade(wood, 0.7));
        rrect(7.0, 3.0, LOG_W - 14.0, LOG_H - 6.0, 5.0, wood);
        draw_rectangle(8.0, 5.0, LOG_W - 16.0, 3.0, shade(wood, 1.35));
        draw_rectangle(8.0, LOG_H - 8.0, LOG_W - 16.0, 2.0, shade(wood, 0.6));
        for x in [20.0, 45.0, 70.0] {
            draw_line(x, 4.0, x + 6.0, LOG_H - 4.0, 1.0, alpha(BLACK, 0.3));
        }
        for x in [8.0, LOG_W - 8.0] {
            draw_circle(x, LOG_H / 2.0, 8.0, Color::from_hex(0xc9a86a));
            draw_circle_lines(x, LOG_H / 2.0, 5.0, 1.0, Color::from_hex(0x8a6a3c));
            draw_circle_lines(x, LOG_H / 2.0, 2.0, 1.0, Color::from_hex(0x8a6a3c));
        }
    })
}

/// A scooter with a helmeted rider, front at the top.
fn bake_scooter(variant: usize) -> RenderTarget {
    sprites::bake(SCOOT_W, SCOOT_H, 3.0, move || {
        let body = match variant {
            0 => Color::from_hex(0xd9302b),
            1 => Color::from_hex(0x1e4ea3),
            2 => Color::from_hex(0xf2f2ee),
            _ => Color::from_hex(0x2c2c2c),
        };
        let cx = SCOOT_W / 2.0;
        rrect(cx - 2.5, 1.0, 5.0, 8.0, 2.0, Color::from_hex(0x1b1b1e));
        rrect(cx - 2.5, SCOOT_H - 9.0, 5.0, 8.0, 2.0, Color::from_hex(0x1b1b1e));
        rrect(cx - 5.0, 7.0, 10.0, 22.0, 4.0, shade(body, 0.7));
        rrect(cx - 4.0, 8.0, 8.0, 20.0, 3.0, body);
        draw_line(cx - 7.0, 10.0, cx + 7.0, 10.0, 1.6, Color::from_hex(0x333));
        draw_circle(cx, 9.0, 1.6, Color::from_hex(0xfff2b0));
        // Rider: shoulders, helmet.
        draw_ellipse(cx, 18.0, 6.0, 3.6, 0.0, Color::from_hex(0x3a8fd9));
        draw_circle(cx, 16.0, 3.4, Color::from_hex(0xf2c230));
        draw_circle(cx - 1.0, 15.0, 1.2, alpha(WHITE, 0.4));
        rrect(cx - 3.0, SCOOT_H - 12.0, 6.0, 3.0, 1.0, Color::from_hex(0xc0241e));
    })
}

/// Water buffalo: a big dark slab with wide swept horns.
fn bake_buffalo() -> RenderTarget {
    sprites::bake(BUF_W, BUF_H, 3.0, || {
        let base = Color::from_hex(0x3e3a3a);
        let (cx, cy) = (BUF_W / 2.0, 42.0);
        draw_ellipse(cx, cy, 14.0, 29.0, 0.0, shade(base, 0.8));
        draw_ellipse(cx, cy - 15.0, 17.5, 11.0, 0.0, shade(base, 0.8));
        draw_ellipse(cx, cy + 16.0, 16.0, 10.0, 0.0, shade(base, 0.8));
        draw_ellipse(cx - 0.5, cy - 1.0, 12.5, 27.5, 0.0, base);
        draw_ellipse(cx - 0.5, cy - 15.5, 16.0, 9.5, 0.0, base);
        draw_ellipse(cx - 0.5, cy + 15.5, 14.5, 8.5, 0.0, base);
        draw_ellipse(cx, cy - 12.0, 10.0, 8.0, 0.0, shade(base, 1.15));
        draw_line(cx, cy - 6.0, cx, cy + 22.0, 1.4, alpha(shade(base, 0.6), 0.6));
        // Mud on the back.
        soft_ellipse(cx + 5.0, cy + 6.0, 7.0, 5.0, Color::new(0.45, 0.35, 0.25, 0.5), 2);
        draw_line(cx, cy + 25.0, cx + 4.0, cy + 32.0, 1.8, shade(base, 0.9));
        draw_circle(cx + 4.5, cy + 32.5, 2.0, Color::from_hex(0x222));
        // Head and the horns: a wide crescent.
        draw_circle(cx, 14.0, 10.0, shade(base, 0.9));
        draw_circle(cx, 13.0, 9.0, base);
        draw_ellipse(cx, 8.0, 6.0, 4.0, 0.0, Color::from_hex(0x5a5252));
        draw_circle(cx - 2.5, 7.0, 0.9, Color::from_hex(0x111));
        draw_circle(cx + 2.5, 7.0, 0.9, Color::from_hex(0x111));
        for sgn in [-1.0, 1.0] {
            let pts: Vec<Vec2> = (0..8).map(|i| {
                let t = i as f32 / 7.0;
                let a = 0.2 + t * 1.4;
                vec2(cx + sgn * (6.0 + a.sin() * 18.0), 12.0 - (a.cos() * 10.0 - 10.0) - t * 2.0)
            }).collect();
            for w in pts.windows(2) {
                draw_line(w[0].x, w[0].y, w[1].x, w[1].y, 3.2, Color::from_hex(0x6a645a));
            }
        }
        draw_circle(cx - 4.0, 12.0, 1.2, Color::from_hex(0x111));
        draw_circle(cx + 4.0, 12.0, 1.2, Color::from_hex(0x111));
    })
}

/// A pothole: a jagged hole with a broken, flaking tarmac rim, loose chunks
/// and cracks running out from the edge, water pooled in the bottom.
fn bake_pothole() -> RenderTarget {
    sprites::bake(POT_W, POT_H, 3.0, || {
        let mut r = Rng::new(1400);
        let c = vec2(POT_W / 2.0, POT_H / 2.0);
        // Alternate spikes and deep notches round the outline.
        let n = 22;
        let pts = jagged(&mut r, c, 19.0, 12.5, n);
        let scaled = |k: f32, off: Vec2| -> Vec<Vec2> { pts.iter().map(|p| c + off + (*p - c) * k).collect() };
        // Cracks radiating out from the notches.
        for i in (1..n).step_by(3) {
            let mut p = pts[i];
            let mut d = (p - c).normalize_or_zero();
            let segs = r.range_i(2, 4);
            for _ in 0..segs {
                let q = p + d * r.range(3.0, 7.0);
                draw_line(p.x, p.y, q.x, q.y, 1.1, Color::from_hex(0x2a292c));
                p = q;
                d = (d + vec2(r.gauss() * 0.6, r.gauss() * 0.6)).normalize_or_zero();
            }
        }
        // Broken rim: lighter crushed tarmac, then a dark shadowed lip.
        fill_star(c, &scaled(1.22, Vec2::ZERO), Color::from_hex(0x6a676a));
        fill_star(c, &scaled(1.1, vec2(1.0, 1.5)), Color::from_hex(0x4a484c));
        fill_star(c, &pts, Color::from_hex(0x1a191d));
        // Stepped bottom, offset so one wall catches the light.
        fill_star(c + vec2(-2.0, -2.0), &scaled(0.62, vec2(-2.0, -2.0)), Color::from_hex(0x2a282f));
        fill_star(c + vec2(-1.0, -1.0), &scaled(0.38, vec2(-1.0, -1.0)), Color::from_hex(0x121216));
        // Muddy water in the low corner.
        draw_ellipse(c.x + 3.5, c.y + 3.5, 7.5, 3.5, 0.3, Color::new(0.33, 0.4, 0.5, 0.85));
        draw_ellipse(c.x + 2.0, c.y + 2.5, 3.0, 1.2, 0.3, Color::new(0.8, 0.88, 0.95, 0.4));
        // Loose chunks scattered round the rim.
        for _ in 0..14 {
            let a = r.range(0.0, std::f32::consts::TAU);
            let d = r.range(1.05, 1.5);
            let p = vec2(c.x + a.cos() * 19.0 * d, c.y + a.sin() * 12.5 * d);
            let sz = r.range(1.2, 3.2);
            let q: Vec<Vec2> = (0..5).map(|k| { let b = k as f32 / 5.0 * std::f32::consts::TAU; p + vec2(b.cos(), b.sin()) * sz * r.range(0.6, 1.2) }).collect();
            fill_star(p, &q, if r.chance(0.5) { Color::from_hex(0x6e6b6e) } else { Color::from_hex(0x3c3a3e) });
        }
    })
}

/// A rhino seen from above, head at the top: a grey slab of a body with
/// skin folds, a wide head and two horns.
fn bake_rhino() -> RenderTarget {
    sprites::bake(RHINO_W, RHINO_H, 3.0, || {
        let hide = Color::from_hex(0x7d7a78);
        let dark = shade(hide, 0.72);
        let (cx, cy) = (RHINO_W / 2.0, 54.0);
        // Legs: thick stumps either side.
        for (lx, ly) in [(14.0, 36.0), (RHINO_W - 14.0, 36.0), (15.0, 76.0), (RHINO_W - 15.0, 76.0)] {
            draw_ellipse(lx, ly, 6.0, 8.0, 0.0, dark);
        }
        // Body: a long slab, heavy across the shoulders, narrower at the hips.
        draw_ellipse(cx, cy, 16.0, 40.0, 0.0, dark);
        draw_ellipse(cx, cy - 18.0, 21.0, 15.0, 0.0, dark);
        draw_ellipse(cx, cy + 20.0, 18.0, 13.0, 0.0, dark);
        draw_ellipse(cx - 0.5, cy - 1.0, 14.5, 38.0, 0.0, hide);
        draw_ellipse(cx - 0.5, cy - 18.5, 19.5, 13.5, 0.0, hide);
        draw_ellipse(cx - 0.5, cy + 19.5, 16.5, 11.5, 0.0, hide);
        draw_ellipse(cx - 3.0, cy - 14.0, 9.0, 14.0, 0.0, shade(hide, 1.08));
        // Skin folds across the shoulders and rump.
        for (y, w) in [(30.0, 17.0), (36.0, 19.0), (68.0, 15.0), (76.0, 13.0)] {
            draw_line(cx - w, y, cx + w, y + 1.5, 1.6, alpha(dark, 0.8));
        }
        draw_line(cx, cy - 20.0, cx, cy + 30.0, 1.4, alpha(dark, 0.5));
        // Tail.
        draw_line(cx, cy + 34.0, cx + 4.0, cy + 42.0, 2.2, dark);
        draw_circle(cx + 4.5, cy + 42.5, 2.0, shade(dark, 0.8));
        // Head: wide, low, with ears, then the two horns.
        draw_ellipse(cx, 19.0, 15.0, 13.0, 0.0, dark);
        draw_ellipse(cx, 18.0, 13.5, 11.5, 0.0, hide);
        for sgn in [-1.0, 1.0] {
            draw_ellipse(cx + sgn * 13.0, 22.0, 4.0, 5.5, sgn * 0.4, dark);
            draw_ellipse(cx + sgn * 13.0, 22.0, 2.2, 3.5, sgn * 0.4, Color::from_hex(0x5a4f4c));
        }
        draw_circle(cx - 6.0, 14.0, 1.3, Color::from_hex(0x111));
        draw_circle(cx + 6.0, 14.0, 1.3, Color::from_hex(0x111));
        // Front horn, long and curved back; a smaller second horn behind it.
        let horn = Color::from_hex(0xd8cfbf);
        fill_convex(&[vec2(cx - 4.0, 10.0), vec2(cx + 4.0, 10.0), vec2(cx + 1.5, -1.0), vec2(cx - 1.0, -1.0)], shade(horn, 0.85));
        fill_convex(&[vec2(cx - 2.5, 9.0), vec2(cx + 2.5, 9.0), vec2(cx + 0.5, 0.0)], horn);
        draw_ellipse(cx, 13.5, 3.0, 2.4, 0.0, shade(horn, 0.9));
        draw_circle(cx, 13.0, 2.0, horn);
    })
}

/// A zebra seen from above, head at the top: white with bold black stripes,
/// a bristle mane down the spine and a tufted tail.
fn bake_zebra() -> RenderTarget {
    sprites::bake(ZEB_W, ZEB_H, 3.0, || {
        let white = Color::from_hex(0xf2efe8);
        let black = Color::from_hex(0x1c1a1a);
        let (cx, cy) = (ZEB_W / 2.0, 40.0);
        // Legs.
        for (lx, ly) in [(11.0, 26.0), (ZEB_W - 11.0, 26.0), (11.5, 58.0), (ZEB_W - 11.5, 58.0)] {
            draw_ellipse(lx, ly, 3.0, 6.5, 0.0, shade(white, 0.8));
            draw_line(lx, ly - 2.0, lx, ly + 2.0, 2.0, black);
        }
        // Body: a slim barrel with shoulders and a rounded rump.
        draw_ellipse(cx, cy, 10.5, 27.0, 0.0, shade(white, 0.78));
        draw_ellipse(cx, cy - 13.0, 13.0, 10.0, 0.0, shade(white, 0.78));
        draw_ellipse(cx, cy + 15.0, 12.0, 9.0, 0.0, shade(white, 0.78));
        draw_ellipse(cx - 0.3, cy - 1.0, 9.3, 25.5, 0.0, white);
        draw_ellipse(cx - 0.3, cy - 13.5, 11.8, 8.8, 0.0, white);
        draw_ellipse(cx - 0.3, cy + 14.5, 10.8, 7.8, 0.0, white);
        // Stripes: curved bands from the spine down each flank, narrowing toward the rump.
        for i in 0..9 {
            let t = i as f32 / 8.0;
            let y = cy - 20.0 + t * 40.0;
            let half = 11.5 * (1.0 - (t - 0.45).abs() * 1.3).max(0.35);
            let bend = 2.5 + t * 3.0;
            for sgn in [-1.0, 1.0] {
                let x0 = cx + sgn * 2.0;
                let x1 = cx + sgn * half;
                draw_line(x0, y, x1 * 0.55 + x0 * 0.45, y + bend * 0.6, 2.2, black);
                draw_line(x1 * 0.55 + x0 * 0.45, y + bend * 0.6, x1, y + bend, 2.2, black);
            }
        }
        // Mane: a dark bristle strip along the spine with notches.
        draw_line(cx, cy - 22.0, cx, cy + 8.0, 3.0, black);
        for k in 0..6 {
            let y = cy - 20.0 + k as f32 * 5.0;
            draw_line(cx - 2.5, y, cx + 2.5, y + 1.0, 1.0, shade(white, 0.9));
        }
        // Tail with a black tuft.
        draw_line(cx, cy + 23.0, cx + 3.0, cy + 29.0, 1.6, shade(white, 0.85));
        draw_ellipse(cx + 3.5, cy + 30.0, 2.2, 3.0, 0.3, black);
        // Head and neck: long muzzle, dark nose, upright ears.
        draw_ellipse(cx, 19.0, 7.0, 9.0, 0.0, shade(white, 0.8));
        draw_ellipse(cx, 18.5, 6.0, 8.0, 0.0, white);
        for k in 0..3 {
            let y = 14.0 + k as f32 * 4.0;
            draw_line(cx - 5.5, y, cx + 5.5, y, 1.6, black);
        }
        draw_ellipse(cx, 9.0, 4.5, 4.0, 0.0, shade(white, 0.9));
        draw_ellipse(cx, 7.0, 3.5, 2.5, 0.0, black);
        for sgn in [-1.0, 1.0] {
            draw_ellipse(cx + sgn * 6.5, 13.0, 2.0, 3.5, sgn * 0.3, shade(white, 0.85));
            draw_ellipse(cx + sgn * 6.5, 13.0, 1.0, 2.0, sgn * 0.3, black);
        }
        draw_circle(cx - 3.5, 12.0, 1.0, Color::from_hex(0x111));
        draw_circle(cx + 3.5, 12.0, 1.0, Color::from_hex(0x111));
    })
}

/// A heap of tyres, some glowing from inside.
fn bake_barricade() -> RenderTarget {
    sprites::bake(BAR_W, BAR_H, 3.0, || {
        let mut r = Rng::new(1300);
        let (cx, cy) = (BAR_W / 2.0 - 3.0, BAR_H / 2.0 - 2.0);
        draw_ellipse(cx + 5.0, cy + 6.0, 24.0, 15.0, 0.0, alpha(BLACK, 0.35));
        draw_ellipse(cx, cy + 4.0, 24.0, 13.0, 0.0, Color::from_hex(0x2a2622));
        for _ in 0..9 {
            let (tx, ty) = (cx + r.gauss() * 12.0, cy + r.gauss() * 7.0);
            let rad = r.range(6.0, 8.5);
            draw_circle(tx, ty, rad, Color::from_hex(0x1b1b1e));
            draw_circle_lines(tx, ty, rad - 1.5, 1.0, Color::from_hex(0x333));
            draw_circle(tx, ty, rad * 0.45, if r.chance(0.4) { Color::from_hex(0xff6a1a) } else { Color::from_hex(0x3a3a3e) });
        }
        // Charred planks.
        for _ in 0..3 {
            draw_rectangle_ex(cx + r.gauss() * 12.0, cy + r.gauss() * 6.0, r.range(14.0, 22.0), 3.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: r.range(0.0, 3.1), color: Color::from_hex(0x3a2a1a) });
        }
    })
}

/// A burst water main at the kerb: a pipe stub and a cracked collar.
fn bake_pipe() -> RenderTarget {
    sprites::bake(PIPE_W, PIPE_H, 3.0, || {
        let (cx, cy) = (PIPE_W / 2.0, PIPE_H / 2.0);
        rrect(2.0 + 3.0, cy - 5.0 + 4.0, 26.0, 10.0, 4.0, alpha(BLACK, 0.35));
        rrect(2.0, cy - 5.0, 26.0, 10.0, 4.0, Color::from_hex(0x6a6f78));
        rrect(2.0, cy - 5.0, 26.0, 4.0, 3.0, Color::from_hex(0x9aa0a8));
        rrect(20.0, cy - 7.0, 8.0, 14.0, 2.0, Color::from_hex(0x4a4f58));
        draw_line(26.0, cy - 3.0, 30.0, cy + 2.0, 1.5, Color::from_hex(0x222));
        // Broken tarmac around it.
        for (dx, dy) in [(-6.0, -8.0), (4.0, 9.0), (10.0, -7.0)] {
            draw_circle(cx + dx, cy + dy, 2.5, Color::from_hex(0x3a3a3e));
        }
        draw_ellipse(32.0, cy, 9.0, 6.0, 0.0, Color::new(0.5, 0.65, 0.8, 0.8));
    })
}

/// A big colourful kerbside heap: bags, boxes, bottles, a tyre, and flies.
fn bake_garbage_heap(variant: usize, th: &Theme) -> RenderTarget {
    let cloth = th.cloth.clone();
    sprites::bake(GARB_W, GARB_H, 3.0, move || {
        let mut r = Rng::new(600 + variant as u64);
        let (cx, cy) = (GARB_W / 2.0 - 4.0, GARB_H / 2.0 - 4.0);
        let mut pts = Vec::new();
        let n = 14;
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let rad = 1.0 + r.gauss() * 0.12;
            pts.push(vec2(cx + a.cos() * 44.0 * rad, cy + a.sin() * 30.0 * rad));
        }
        let shadow: Vec<Vec2> = pts.iter().map(|p| *p + vec2(6.0, 8.0)).collect();
        fill_convex(&shadow, alpha(BLACK, 0.35));
        fill_convex(&pts, Color::from_hex(0x5e544a));
        let inner: Vec<Vec2> = pts.iter().map(|p| vec2(cx + (p.x - cx) * 0.7, cy - 4.0 + (p.y - cy) * 0.7)).collect();
        fill_convex(&inner, Color::from_hex(0x6f6459));
        for _ in 0..r.range_i(4, 7) {
            let (bx, by) = (cx + r.gauss() * 22.0, cy + r.gauss() * 14.0);
            let rot = r.range(0.0, 3.1);
            draw_ellipse(bx, by, r.range(9.0, 14.0), r.range(6.0, 9.0), rot, Color::from_hex(0x1f1f23));
            draw_ellipse(bx - 2.0, by - 2.0, 4.0, 2.0, rot, alpha(WHITE, 0.18));
        }
        for _ in 0..r.range_i(2, 4) {
            let (bx, by) = (cx + r.gauss() * 24.0, cy + r.gauss() * 14.0);
            let (w, h) = (r.range(12.0, 20.0), r.range(9.0, 14.0));
            let rot = r.gauss() * 0.5;
            draw_rectangle_ex(bx + 2.0, by + 3.0, w, h, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: alpha(BLACK, 0.3) });
            draw_rectangle_ex(bx, by, w, h, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: Color::from_hex(0xb8925a) });
            draw_rectangle_ex(bx, by, w * 0.9, 2.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: Color::from_hex(0x8a6a3c) });
        }
        for _ in 0..r.range_i(26, 40) {
            let col = *r.pick(&cloth);
            let (gx, gy) = (cx + r.gauss() * 26.0, cy + r.gauss() * 16.0);
            match r.range_i(0, 3) {
                0 => draw_rectangle_ex(gx, gy, r.range(5.0, 11.0), r.range(3.0, 6.0), DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: r.range(0.0, 3.1), color: col }),
                1 => {
                    draw_circle(gx, gy, r.range(2.5, 4.5), col);
                    draw_circle(gx - 1.0, gy - 1.0, 1.2, alpha(WHITE, 0.4));
                }
                2 => {
                    let rot = r.range(0.0, 3.1);
                    draw_rectangle_ex(gx, gy, 10.0, 3.5, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: Color::from_hex(0x3f8f5a) });
                    draw_rectangle_ex(gx + rot.cos() * 6.0, gy + rot.sin() * 6.0, 4.0, 2.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: Color::from_hex(0x2a6a40) });
                }
                _ => draw_ellipse(gx, gy, 5.0, 2.0, r.range(0.0, 3.1), Color::from_hex(0xf2d03c)),
            }
        }
        let (tx, ty) = (cx + r.gauss() * 20.0, cy + r.gauss() * 10.0);
        draw_circle(tx, ty, 8.0, Color::from_hex(0x1c1c1e));
        draw_circle(tx, ty, 4.0, Color::from_hex(0x5e544a));
        let (bx, by) = (cx + r.gauss() * 22.0, cy + r.gauss() * 12.0);
        draw_circle(bx, by, 5.0, Color::from_hex(0xd9302b));
        draw_circle(bx, by, 3.2, Color::from_hex(0xf06a5a));
        for _ in 0..8 {
            draw_circle(cx + r.gauss() * 34.0, cy - 12.0 + r.gauss() * 12.0, 0.9, Color::from_hex(0x222));
        }
    })
}

/// A sheet of black ice: a glassy, faintly blue patch with a frosted rim,
/// cracks and a few bright glints. Drawn translucent so the road shows through.
fn bake_ice() -> RenderTarget {
    sprites::bake(ICE_W, ICE_H, 3.0, || {
        let mut r = Rng::new(3100);
        let c = vec2(ICE_W / 2.0, ICE_H / 2.0);
        let pts = jagged(&mut r, c, ICE_W * 0.47, ICE_H * 0.44, 26);
        let smooth: Vec<Vec2> = pts.iter().map(|p| c + (*p - c) * 0.96).collect();
        fill_star(c, &pts, Color::new(0.85, 0.93, 1.0, 0.35));
        fill_star(c, &smooth, Color::new(0.55, 0.75, 0.9, 0.42));
        let inner: Vec<Vec2> = pts.iter().map(|p| c + (*p - c) * 0.8 + vec2(-3.0, -2.0)).collect();
        fill_star(c + vec2(-3.0, -2.0), &inner, Color::new(0.35, 0.5, 0.65, 0.35));
        for _ in 0..5 {
            let mut p = c + vec2(r.gauss() * 20.0, r.gauss() * 10.0);
            let mut d = vec2(r.gauss(), r.gauss()).normalize_or_zero();
            for _ in 0..r.range_i(3, 6) {
                let q = p + d * r.range(6.0, 16.0);
                draw_line(p.x, p.y, q.x, q.y, 1.0, Color::new(0.9, 0.97, 1.0, 0.55));
                p = q;
                d = (d + vec2(r.gauss() * 0.5, r.gauss() * 0.5)).normalize_or_zero();
            }
        }
        for _ in 0..7 {
            let (x, y) = (c.x + r.gauss() * 30.0, c.y + r.gauss() * 14.0);
            let len = r.range(8.0, 26.0);
            draw_line(x, y, x + len, y - len * 0.25, 1.5, Color::new(1.0, 1.0, 1.0, r.range(0.35, 0.7)));
        }
        for p in &pts {
            draw_circle(p.x, p.y, r.range(1.0, 2.2), Color::new(1.0, 1.0, 1.0, 0.5));
        }
    })
}

/// A boulder: a faceted grey lump with a dusting of snow.
fn bake_boulder(variant: usize) -> RenderTarget {
    sprites::bake(ROCK_W, ROCK_H, 3.0, move || {
        let mut r = Rng::new(4200 + variant as u64);
        let c = vec2(ROCK_W / 2.0, ROCK_H / 2.0);
        let pts = jagged(&mut r, c, ROCK_W * 0.45, ROCK_H * 0.44, 9);
        fill_star(c, &pts, Color::from_hex(0x4e4b4a));
        let mid: Vec<Vec2> = pts.iter().map(|p| c + (*p - c) * 0.8 - vec2(2.0, 2.5)).collect();
        fill_star(c - vec2(2.0, 2.5), &mid, Color::from_hex(0x6e6b6a));
        let top: Vec<Vec2> = pts.iter().map(|p| c + (*p - c) * 0.5 - vec2(4.0, 5.0)).collect();
        fill_star(c - vec2(4.0, 5.0), &top, Color::from_hex(0x8d8a88));
        for _ in 0..4 {
            let a = pts[r.range_i(0, 8) as usize];
            draw_line(c.x - 3.0, c.y - 4.0, a.x, a.y, 1.0, alpha(BLACK, 0.3));
        }
        draw_ellipse(c.x - 6.0, c.y - 8.0, 7.0, 3.5, -0.3, alpha(WHITE, 0.8));
        draw_ellipse(c.x + 5.0, c.y - 4.0, 4.0, 2.0, 0.4, alpha(WHITE, 0.6));
    })
}

/// A mountain goat from above, head at the top: cream coat, dark face,
/// horns swept back, a beard.
fn bake_goat() -> RenderTarget {
    sprites::bake(GOAT_W, GOAT_H, 3.0, || {
        let base = Color::from_hex(0xece6d8);
        let dark = Color::from_hex(0x4a3a2a);
        let (cx, cy) = (GOAT_W / 2.0, 22.0);
        draw_ellipse(cx, cy, 6.5, 12.5, 0.0, shade(base, 0.8));
        draw_ellipse(cx - 0.3, cy - 0.5, 5.8, 11.5, 0.0, base);
        draw_ellipse(cx, cy - 6.0, 4.2, 4.0, 0.0, shade(base, 1.06));
        draw_line(cx, cy - 2.0, cx, cy + 9.0, 1.0, alpha(shade(base, 0.6), 0.5));
        draw_ellipse(cx + 1.5, cy + 3.0, 3.0, 4.0, 0.3, alpha(Color::from_hex(0xb8ad98), 0.8));
        draw_line(cx, cy + 11.0, cx + 1.5, cy + 15.0, 1.4, base);
        for (lx, ly) in [(-5.0, -5.0), (5.0, -5.0), (-5.0, 7.0), (5.0, 7.0)] {
            draw_circle(cx + lx, cy + ly, 1.3, dark);
        }
        draw_circle(cx, 8.0, 4.5, shade(base, 0.9));
        draw_circle(cx, 7.5, 4.0, base);
        draw_ellipse(cx, 4.5, 2.6, 2.0, 0.0, Color::from_hex(0x3a2a1a));
        draw_circle(cx - 1.8, 6.5, 0.7, Color::from_hex(0x111));
        draw_circle(cx + 1.8, 6.5, 0.7, Color::from_hex(0x111));
        draw_line(cx - 2.0, 6.0, cx - 5.0, 13.0, 1.6, dark);
        draw_line(cx + 2.0, 6.0, cx + 5.0, 13.0, 1.6, dark);
        draw_line(cx, 3.0, cx, 0.8, 1.4, shade(base, 0.9));
    })
}

/// A brown bear from above, head at the top: a heavy body with a shoulder
/// hump, paws out to the sides, round ears and a pale muzzle.
fn bake_bear() -> RenderTarget {
    sprites::bake(BEAR_W, BEAR_H, 3.0, || {
        let base = Color::from_hex(0x4a3222);
        let (cx, cy) = (BEAR_W / 2.0, 40.0);
        draw_ellipse(cx, cy, 15.0, 24.0, 0.0, shade(base, 0.75));
        draw_ellipse(cx - 0.5, cy - 1.0, 13.5, 22.5, 0.0, base);
        draw_ellipse(cx - 1.0, cy - 8.0, 11.0, 10.0, 0.0, shade(base, 1.12));
        draw_ellipse(cx, cy + 12.0, 12.0, 8.0, 0.0, shade(base, 0.9));
        for (px, py) in [(-13.0, -12.0), (13.0, -12.0), (-12.0, 14.0), (12.0, 14.0)] {
            draw_ellipse(cx + px, cy + py, 4.5, 3.5, 0.0, shade(base, 0.85));
            for k in 0..3 {
                draw_circle(cx + px + (k as f32 - 1.0) * 2.5, cy + py + if py < 0.0 { -3.5 } else { 3.5 }, 0.8, Color::from_hex(0x1a1410));
            }
        }
        let mut r = Rng::new(5300);
        for _ in 0..30 {
            let (x, y) = (cx + r.gauss() * 7.0, cy + r.gauss() * 12.0);
            draw_line(x, y, x + r.gauss(), y + 2.5, 1.0, alpha(shade(base, if r.chance(0.5) { 1.3 } else { 0.7 }), 0.6));
        }
        draw_circle(cx, 13.0, 10.5, shade(base, 0.85));
        draw_circle(cx - 0.5, 12.5, 9.5, base);
        for sx in [-7.5, 7.5] {
            draw_circle(cx + sx, 6.5, 3.5, shade(base, 0.9));
            draw_circle(cx + sx, 6.5, 1.8, Color::from_hex(0x7a5a44));
        }
        draw_ellipse(cx, 6.5, 5.0, 3.8, 0.0, Color::from_hex(0x8a6a50));
        draw_ellipse(cx, 4.5, 2.6, 1.8, 0.0, Color::from_hex(0x141010));
        draw_circle(cx - 3.5, 10.5, 1.1, Color::from_hex(0x111));
        draw_circle(cx + 3.5, 10.5, 1.1, Color::from_hex(0x111));
    })
}

/// A boxy estate car with a roof box or skis on top, front at the top.
fn bake_tourist(variant: usize) -> RenderTarget {
    sprites::bake(TOUR_W, TOUR_H, 3.0, move || {
        let body = match variant {
            0 => Color::from_hex(0xc8ccd0),
            1 => Color::from_hex(0xb0322a),
            _ => Color::from_hex(0x2f5fa0),
        };
        let glass = Color::from_hex(0x27394b);
        for (wx, wy) in [(1.0, 12.0), (TOUR_W - 7.0, 12.0), (1.0, 58.0), (TOUR_W - 7.0, 58.0)] {
            rrect(wx, wy, 6.0, 13.0, 2.0, Color::from_hex(0x1b1b1e));
        }
        rrect(4.0, 2.0, TOUR_W - 8.0, TOUR_H - 4.0, 6.0, shade(body, 0.65));
        rrect(5.5, 3.5, TOUR_W - 11.0, TOUR_H - 7.0, 5.0, body);
        draw_rectangle(7.0, 6.0, TOUR_W - 14.0, 12.0, shade(body, 1.1));
        quad([vec2(9.0, 18.0), vec2(TOUR_W - 9.0, 18.0), vec2(TOUR_W - 7.0, 30.0), vec2(7.0, 30.0)], glass);
        draw_line(11.0, 20.0, 17.0, 28.0, 1.2, alpha(WHITE, 0.3));
        for y in [34.0, 46.0] {
            draw_rectangle(5.5, y, 3.0, 10.0, glass);
            draw_rectangle(TOUR_W - 8.5, y, 3.0, 10.0, glass);
        }
        quad([vec2(8.0, TOUR_H - 20.0), vec2(TOUR_W - 8.0, TOUR_H - 20.0), vec2(TOUR_W - 10.0, TOUR_H - 10.0), vec2(10.0, TOUR_H - 10.0)], glass);
        if variant == 1 {
            for (i, x) in [12.0, 17.0, 27.0, 32.0].iter().enumerate() {
                rrect(*x, 24.0, 3.0, 42.0, 1.5, if i < 2 { Color::from_hex(0xf2c230) } else { Color::from_hex(0x2a2a2e) });
            }
            draw_rectangle(10.0, 34.0, TOUR_W - 20.0, 2.0, Color::from_hex(0x3a3a3e));
            draw_rectangle(10.0, 56.0, TOUR_W - 20.0, 2.0, Color::from_hex(0x3a3a3e));
        } else {
            rrect(12.0, 30.0, TOUR_W - 24.0, 36.0, 5.0, Color::from_hex(0x2a2a2e));
            rrect(14.0, 32.0, TOUR_W - 28.0, 32.0, 4.0, Color::from_hex(0x3c3c42));
            draw_line(14.0, 48.0, TOUR_W - 14.0, 48.0, 1.0, alpha(BLACK, 0.4));
        }
        for lx in [8.0, TOUR_W - 16.0] {
            rrect(lx, 4.0, 8.0, 4.0, 1.5, Color::from_hex(0xfff2b0));
            rrect(lx, TOUR_H - 8.0, 8.0, 4.0, 1.5, Color::from_hex(0xc0241e));
        }
        rrect(0.5, 26.0, 5.0, 4.0, 1.5, Color::from_hex(0x2e2e33));
        rrect(TOUR_W - 5.5, 26.0, 5.0, 4.0, 1.5, Color::from_hex(0x2e2e33));
        rrect(TOUR_W / 2.0 - 7.0, TOUR_H - 7.0, 14.0, 3.0, 1.0, Color::from_hex(0xf2f2ee));
    })
}

/// A snowplough: orange cab, a wide angled blade out front with hazard
/// chevrons, and a grit hopper behind. Front at the top.
fn bake_plough() -> RenderTarget {
    sprites::bake(PLOUGH_W, PLOUGH_H, 3.0, || {
        let orange = Color::from_hex(0xf28c1e);
        let cx = PLOUGH_W / 2.0;
        for (wx, wy) in [(1.0, 36.0), (PLOUGH_W - 8.0, 36.0), (1.0, 96.0), (PLOUGH_W - 8.0, 96.0), (1.0, 112.0), (PLOUGH_W - 8.0, 112.0)] {
            rrect(wx, wy, 7.0, 15.0, 2.0, Color::from_hex(0x1b1b1e));
        }
        rrect(5.0, 58.0, PLOUGH_W - 10.0, PLOUGH_H - 62.0, 3.0, Color::from_hex(0x3c3c42));
        rrect(8.0, 62.0, PLOUGH_W - 16.0, PLOUGH_H - 70.0, 2.0, Color::from_hex(0x6a6258));
        let mut r = Rng::new(6100);
        for _ in 0..60 {
            draw_circle(r.range(10.0, PLOUGH_W - 10.0), r.range(64.0, PLOUGH_H - 10.0), r.range(0.8, 1.8), shade(Color::from_hex(0x8a8070), r.range(0.7, 1.3)));
        }
        draw_rectangle(5.0, 58.0, PLOUGH_W - 10.0, 3.0, orange);
        draw_rectangle(5.0, PLOUGH_H - 7.0, PLOUGH_W - 10.0, 3.0, orange);
        rrect(4.0, 20.0, PLOUGH_W - 8.0, 38.0, 5.0, shade(orange, 0.65));
        rrect(5.5, 21.5, PLOUGH_W - 11.0, 35.0, 4.0, orange);
        quad([vec2(10.0, 26.0), vec2(PLOUGH_W - 10.0, 26.0), vec2(PLOUGH_W - 8.0, 40.0), vec2(8.0, 40.0)], Color::from_hex(0x27394b));
        draw_line(12.0, 28.0, 20.0, 38.0, 1.2, alpha(WHITE, 0.3));
        draw_circle(cx, 48.0, 3.5, Color::from_hex(0xffb020));
        rrect(8.0, 21.0, 8.0, 4.0, 1.5, Color::from_hex(0xfff2b0));
        rrect(PLOUGH_W - 16.0, 21.0, 8.0, 4.0, 1.5, Color::from_hex(0xfff2b0));
        quad([vec2(0.0, 2.0), vec2(PLOUGH_W, 8.0), vec2(PLOUGH_W, 18.0), vec2(0.0, 12.0)], Color::from_hex(0x5a5a60));
        for i in 0..6 {
            let x = i as f32 * (PLOUGH_W / 6.0);
            let t = x / PLOUGH_W;
            let t1 = t + 1.0 / 6.0;
            let col = if i % 2 == 0 { Color::from_hex(0xf2c230) } else { Color::from_hex(0x1b1b1e) };
            quad([vec2(x, 3.0 + t * 6.0), vec2(x + PLOUGH_W / 6.0, 3.0 + t1 * 6.0), vec2(x + PLOUGH_W / 6.0, 8.0 + t1 * 6.0), vec2(x, 8.0 + t * 6.0)], col);
        }
        draw_line(0.0, 12.0, PLOUGH_W, 18.0, 2.0, Color::from_hex(0x2a2a2e));
        draw_rectangle(cx - 4.0, 14.0, 8.0, 8.0, Color::from_hex(0x3a3a3e));
        draw_rectangle(cx - 10.0, PLOUGH_H - 4.0, 20.0, 3.0, Color::from_hex(0xc0241e));
    })
}
