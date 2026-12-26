//! Procedural city beyond the pavements. A `ChunkPlan` is derived purely from
//! the chunk index and the theme, so the road texture, the overhead wires and
//! the ambient street life all agree on where everything is.

use crate::consts::*;
use crate::rng::Rng;
use crate::theme::{BuntingStyle, RoadStyle, Theme};
use crate::util::*;
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Roof {
    Concrete,
    Painted,
    Tin,
    Tile,
    Tarp,
    Dome,
    Billboard,
    /// Round thatched hut.
    Thatch,
    /// Shipping-container shop.
    Container,
    /// Alpine chalet: a steep gable under snow, timber walls.
    Chalet,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stall {
    Fruit,
    Fabric,
    Tyres,
    Sacks,
    Buckets,
    Chai,
    Tandoor,
    /// Noodle soup stall with steaming pots.
    Pho,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum KerbItem {
    Tree,
    Scooters,
    Rickshaw,
    Garbage,
    Dog,
    Cart,
    Bollards,
    Puddle,
    Bench,
    /// Flat-topped thorn tree.
    Acacia,
    /// Rusty oil drums.
    Drums,
    TyreStack,
    Goat,
    Rock,
    Termite,
    Cattle,
    BusShelter,
    /// Plastic stools around a street-food spot.
    Stools,
    FlowerCart,
    /// Sari-sari style corner kiosk.
    Kiosk,
    /// Basketball hoop on a post.
    Hoop,
    /// Parked motorbike with a sidecar.
    Tricycle,
    Fern,
    /// A fallen log on the verge.
    Log,
    /// Snow-laden conifer.
    Pine,
    /// Ploughed snow heaped at the roadside.
    Snowbank,
    /// Yellow hiking signpost.
    Signpost,
}

pub struct Lot {
    pub vacant: bool,
    pub side: usize,
    pub wy0: f32,
    pub wy1: f32,
    pub alley: f32,
    pub setback: f32,
    pub roof: Roof,
    pub floors: i32,
    pub awning: bool,
    pub name: Option<usize>,
    pub stall: Option<(Stall, f32)>,
    pub stall_wrecked: bool,
    /// Someone on the roof flying a kite over the road: (world x, world y, colour).
    pub kite: Option<(f32, f32, Color)>,
    pub seed: u64,
}

pub struct Kerb {
    pub side: usize,
    pub kind: KerbItem,
    pub wy: f32,
    pub seed: u64,
    pub wrecked: bool,
}

/// What hitting a pavement object does.
#[derive(Clone, Copy, PartialEq)]
pub enum Solidity {
    /// Trees, poles, bollards: the car stops dead.
    Hard,
    /// Carts, stalls, parked scooters: it smashes and scatters.
    Soft,
    /// Puddles: a splash and nothing else.
    Splash,
    None,
}

impl KerbItem {
    pub fn solidity(self) -> Solidity {
        match self {
            KerbItem::Tree | KerbItem::Bollards | KerbItem::Bench | KerbItem::Acacia | KerbItem::Rock | KerbItem::Termite | KerbItem::BusShelter | KerbItem::Hoop | KerbItem::Log | KerbItem::Pine | KerbItem::Signpost => Solidity::Hard,
            KerbItem::Scooters | KerbItem::Rickshaw | KerbItem::Cart | KerbItem::Garbage | KerbItem::Drums | KerbItem::TyreStack | KerbItem::Stools | KerbItem::FlowerCart | KerbItem::Kiosk | KerbItem::Tricycle | KerbItem::Snowbank => Solidity::Soft,
            KerbItem::Puddle => Solidity::Splash,
            KerbItem::Dog | KerbItem::Goat | KerbItem::Cattle | KerbItem::Fern => Solidity::None,
        }
    }
    pub fn radius(self) -> f32 {
        match self {
            KerbItem::Tree => 9.0,
            KerbItem::Bollards => 16.0,
            KerbItem::Bench => 10.0,
            KerbItem::Scooters => 14.0,
            KerbItem::Rickshaw => 13.0,
            KerbItem::Cart => 12.0,
            KerbItem::Garbage => 12.0,
            KerbItem::Puddle => 10.0,
            KerbItem::Dog | KerbItem::Goat | KerbItem::Cattle => 0.0,
            KerbItem::Acacia => 10.0,
            KerbItem::Drums => 12.0,
            KerbItem::TyreStack => 11.0,
            KerbItem::Rock => 11.0,
            KerbItem::Termite => 9.0,
            KerbItem::BusShelter => 14.0,
            KerbItem::Stools => 12.0,
            KerbItem::FlowerCart => 12.0,
            KerbItem::Kiosk => 16.0,
            KerbItem::Hoop => 6.0,
            KerbItem::Tricycle => 14.0,
            KerbItem::Fern => 0.0,
            KerbItem::Log => 14.0,
            KerbItem::Pine => 9.0,
            KerbItem::Snowbank => 13.0,
            KerbItem::Signpost => 5.0,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            KerbItem::Tree => "TREE!",
            KerbItem::Bollards => "BOLLARD!",
            KerbItem::Bench => "BENCH!",
            KerbItem::Scooters => "SCOOTERS",
            KerbItem::Rickshaw => "RICKSHAW",
            KerbItem::Cart => "CART",
            KerbItem::Garbage => "GARBAGE",
            KerbItem::Puddle => "SPLASH",
            KerbItem::Dog | KerbItem::Goat | KerbItem::Cattle => "",
            KerbItem::Acacia => "TREE!",
            KerbItem::Drums => "DRUMS",
            KerbItem::TyreStack => "TYRES",
            KerbItem::Rock => "ROCK!",
            KerbItem::Termite => "MOUND!",
            KerbItem::BusShelter => "SHELTER!",
            KerbItem::Stools => "STOOLS",
            KerbItem::FlowerCart => "FLOWERS",
            KerbItem::Kiosk => "KIOSK!",
            KerbItem::Hoop => "POST!",
            KerbItem::Tricycle => "TRICYCLE",
            KerbItem::Fern => "",
            KerbItem::Log => "LOG!",
            KerbItem::Pine => "TREE!",
            KerbItem::Snowbank => "SNOWBANK",
            KerbItem::Signpost => "POST!",
        }
    }
}

pub struct WalkerSpawn {
    pub wy: f32,
    pub x: f32,
    pub dir: f32,
    pub speed: f32,
    pub shirt: Color,
    pub skin: Color,
    pub scale: f32,
    pub phase: f32,
}

pub struct DogSpawn {
    pub wy: f32,
    pub x: f32,
    pub dir: f32,
    pub coat: Color,
}

/// Something that interrupts the road: scenic, not a turn you can take.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Feature {
    /// A river across everything, with a bridge carrying the road. `w` is the water width.
    River { w: f32 },
    /// A road joining from one side.
    SideRoad { side: usize, w: f32 },
    /// Roads joining from both sides, with a zebra crossing.
    Crossroad { w: f32 },
    /// A level crossing with barriers up and no train in sight.
    Rail,
}

pub struct RoadFeature {
    pub kind: Feature,
    pub wy: f32,
}

pub struct ChunkPlan {
    pub index: i64,
    pub feature: Option<RoadFeature>,
    pub lots: Vec<Lot>,
    pub kerb: Vec<Kerb>,
    pub poles: Vec<f32>,
    pub bunting: Option<(f32, u64)>,
    pub banner: Option<(f32, usize, usize)>,
    pub emitters: Vec<Vec2>,
    pub walkers: Vec<WalkerSpawn>,
    pub dogs: Vec<DogSpawn>,
}

// Pavement zones, measured from the pavement's inner (kerb) edge outward.
const ZONE_KERB: f32 = 20.0;
const ZONE_WALK: f32 = 32.0;

/// x of the pavement's outer edge (building frontage) for a side.
fn frontage_x(side: usize) -> f32 {
    if side == 0 {
        LEFT_LIMIT
    } else {
        RIGHT_LIMIT
    }
}
/// Signed direction pointing from the road outward for a side.
pub fn outward(side: usize) -> f32 {
    if side == 0 {
        -1.0
    } else {
        1.0
    }
}
/// Centre x of the kerb-side furniture zone.
pub fn kerb_x(side: usize) -> f32 {
    frontage_x(side) - outward(side) * (PAVE_W - ZONE_KERB / 2.0)
}
/// Centre x of the walking lane.
fn walk_x(side: usize) -> f32 {
    frontage_x(side) - outward(side) * (PAVE_W - ZONE_KERB - ZONE_WALK / 2.0)
}
/// Centre x of the outer (shop goods) zone.
pub fn outer_x(side: usize) -> f32 {
    frontage_x(side) - outward(side) * ((PAVE_W - ZONE_KERB - ZONE_WALK) / 2.0)
}
pub fn pole_x(side: usize) -> f32 {
    kerb_x(side) + outward(side) * 4.0
}

pub fn pole_ys(index: i64) -> Vec<f32> {
    let y0 = index as f32 * CHUNK_H;
    let mut r = Rng::from_parts(index, 0x90E);
    vec![y0 + 90.0 + r.range(-30.0, 30.0), y0 + 410.0 + r.range(-30.0, 30.0)]
}

pub fn plan(index: i64, th: &Theme) -> ChunkPlan {
    let y0 = index as f32 * CHUNK_H;
    let y1 = y0 + CHUNK_H;
    let mut r = Rng::from_parts(index, 0x5CE);
    let poles = if th.poles { pole_ys(index) } else { Vec::new() };

    let mut lots = Vec::new();
    for side in 0..2 {
        let mut wy = y0;
        while wy < y1 - 1.0 {
            let (dlo, dhi) = weighted(&mut r, &th.lot_depths);
            let mut depth = r.range(dlo, dhi);
            if y1 - (wy + depth) < 45.0 {
                depth = y1 - wy;
            }
            let roof = weighted(&mut r, &th.roofs);
            let floors = match roof {
                Roof::Concrete | Roof::Painted => r.range_i(1, 4),
                Roof::Tin | Roof::Tarp | Roof::Thatch | Roof::Container => 1,
                Roof::Tile | Roof::Chalet => r.range_i(1, 2),
                Roof::Dome => 2,
                Roof::Billboard => r.range_i(2, 3),
            };
            let vacant = r.chance(th.vacant_chance);
            let alley = match r.range_i(0, 99) {
                0..=34 => 0.0,
                35..=79 => r.range(5.0, 14.0),
                _ => r.range(24.0, 44.0),
            };
            let alley = alley.min((y1 - wy - depth).max(0.0));
            let setback = if r.chance(th.setback_chance) { if th.rural { r.range(60.0, 140.0) } else { r.range(24.0, 50.0) } } else { 0.0 };
            let awning = !vacant && setback == 0.0 && matches!(roof, Roof::Concrete | Roof::Painted | Roof::Tile | Roof::Billboard | Roof::Container | Roof::Tin) && r.chance(0.5);
            let name = if !th.rural && r.chance(0.6) { Some(r.range_i(0, th.shop_names.len() as i32 - 1) as usize) } else { None };
            let stall = if depth > 40.0 && !th.alpine && r.chance(if th.rural { 0.25 } else { 0.45 }) {
                let kind = if th.rural {
                    *r.pick(&[Stall::Fruit, Stall::Sacks, Stall::Buckets, Stall::Tyres])
                } else if th.bunting_style == BuntingStyle::Lanterns {
                    *r.pick(&[Stall::Pho, Stall::Pho, Stall::Fruit, Stall::Fabric, Stall::Buckets])
                } else {
                    *r.pick(&[Stall::Fruit, Stall::Fabric, Stall::Tyres, Stall::Sacks, Stall::Buckets, Stall::Chai, Stall::Tandoor])
                };
                Some((kind, r.range(wy + 14.0, wy + depth - 14.0)))
            } else {
                None
            };
            let kite = if !vacant && matches!(roof, Roof::Concrete | Roof::Painted) && depth > 60.0 && r.chance(th.kite_chance) {
                let fx = frontage_x(side) + outward(side) * r.range(30.0, 90.0);
                Some((fx, r.range(wy + 20.0, wy + depth - 20.0), *r.pick(&th.cloth)))
            } else {
                None
            };
            lots.push(Lot { vacant, side, wy0: wy, wy1: wy + depth, alley, setback, roof, floors, awning, name: if vacant { None } else { name }, stall: if vacant { None } else { stall }, stall_wrecked: false, kite, seed: r.next_u64() });
            wy += depth + alley;
        }
    }

    let mut kerb = Vec::new();
    for side in 0..2 {
        let mut wy = y0 + r.range(0.0, 60.0);
        while wy < y1 - 20.0 {
            let near_pole = poles.iter().any(|p| (p - wy).abs() < 34.0);
            if !near_pole {
                let kind = weighted(&mut r, &th.kerb_items);
                if let Some(kind) = kind {
                    kerb.push(Kerb { side, kind, wy, seed: r.next_u64(), wrecked: false });
                }
            }
            wy += r.range(70.0, 150.0);
        }
    }

    let mut emitters = Vec::new();
    for lot in &lots {
        if let Some((Stall::Chai | Stall::Tandoor | Stall::Pho, wy)) = lot.stall {
            emitters.push(vec2(outer_x(lot.side), wy));
        }
    }

    let mut walkers = Vec::new();
    let mut dogs = Vec::new();
    for side in 0..2 {
        let n = (th.crowd * CHUNK_H / 100.0 * r.range(0.7, 1.3)).round() as i32;
        for _ in 0..n {
            let idle = r.chance(0.15);
            let child = r.chance(0.12);
            walkers.push(WalkerSpawn {
                wy: r.range(y0, y1),
                x: walk_x(side) + r.gauss() * 12.0 + if idle { outward(side) * 14.0 } else { 0.0 },
                dir: if r.chance(0.5) { 1.0 } else { -1.0 },
                speed: if idle { 0.0 } else { r.range(22.0, 52.0) * if child { 1.3 } else { 1.0 } },
                shirt: *r.pick(&th.cloth),
                skin: *r.pick(&th.skin),
                scale: if child { 0.7 } else { r.range(0.88, 1.05) },
                phase: r.range(0.0, 6.28),
            });
        }
        if r.chance(0.35) {
            dogs.push(DogSpawn {
                wy: r.range(y0, y1),
                x: kerb_x(side) + r.gauss() * 6.0,
                dir: if r.chance(0.5) { 1.0 } else { -1.0 },
                coat: *r.pick(&[Color::from_hex(0xc9a46a), Color::from_hex(0x3a3330), Color::from_hex(0xe8e2d6), Color::from_hex(0x8a6a4a)]),
            });
        }
    }

    let bunting = if r.chance(th.bunting_chance) { Some((r.range(y0 + 60.0, y1 - 60.0), r.next_u64())) } else { None };
    let banner = if r.chance(0.10) {
        Some((r.range(y0 + 60.0, y1 - 60.0), r.range_i(0, th.banner_texts.len() as i32 - 1) as usize, r.range_i(0, th.sign_colors.len() as i32 - 2) as usize))
    } else {
        None
    };

    // One scenic interruption per chunk at most, never near the start or finish.
    let finish = LEVEL_LENGTH_M * PX_PER_M;
    let mut feature = None;
    if y0 > 600.0 && y1 < finish - 900.0 {
        let roll = r.f32();
        let wy = r.range(y0 + 200.0, y1 - 200.0);
        let rc = th.river_chance;
        let kind = if roll < rc {
            Some(Feature::River { w: r.range(220.0, 380.0) })
        } else if roll < rc + 0.03 {
            Some(Feature::Rail)
        } else if roll < rc + 0.09 {
            Some(Feature::Crossroad { w: r.range(160.0, 220.0) })
        } else if roll < rc + 0.275 {
            Some(Feature::SideRoad { side: if r.chance(0.5) { 0 } else { 1 }, w: r.range(150.0, 220.0) })
        } else {
            None
        };
        if let Some(kind) = kind {
            // Keep the chunk's poles clear of the water.
            feature = Some(RoadFeature { kind, wy });
        }
    }
    let poles = match &feature {
        Some(RoadFeature { kind: Feature::River { w }, wy }) => poles.into_iter().filter(|p| (p - wy).abs() > w / 2.0 + 30.0).collect(),
        _ => poles,
    };

    ChunkPlan { index, feature, lots, kerb, poles, bunting, banner, emitters, walkers, dogs }
}

/// Live water: streaks, foam and eddies drifting downstream (left to right),
/// drawn every frame over the baked river and kept clear of the bridge deck.
pub fn draw_water(plan: &ChunkPlan, th: &Theme, time: f32, to_screen: &dyn Fn(Vec2) -> Vec2) {
    let Some(f) = &plan.feature else { return };
    let Feature::River { w } = f.kind else { return };
    let (wy0, wy1) = (f.wy - w / 2.0, f.wy + w / 2.0);
    let probe = to_screen(vec2(VW / 2.0, f.wy));
    if probe.y < -w || probe.y > VH + w {
        return;
    }
    let span = VW + 2.0 * XMARGIN + 80.0;
    let light = shade(th.water, 1.5);
    let dark = shade(th.water, 0.7);
    let (deck0, deck1) = (LEFT_LIMIT - 8.0, RIGHT_LIMIT + 8.0);
    let mut r = Rng::from_parts(plan.index, 0xA7E);
    for k in 0..72 {
        let y = r.range(wy0 + 10.0, wy1 - 10.0);
        let speed = r.range(55.0, 120.0);
        let len = r.range(24.0, 90.0);
        let phase = r.range(0.0, span);
        let bright = r.chance(0.6);
        let x = (phase + time * speed).rem_euclid(span) - XMARGIN - 40.0;
        if x + len > deck0 && x < deck1 {
            continue;
        }
        let wob = (time * 2.0 + k as f32).sin() * 1.5;
        let a = to_screen(vec2(x, y));
        let b = to_screen(vec2(x + len, y));
        draw_line(a.x, a.y + wob, b.x, b.y + wob, if bright { 1.6 } else { 2.4 }, alpha(if bright { light } else { dark }, if bright { 0.55 } else { 0.3 }));
    }
    // Foam flecks ride the surface a little faster than the streaks.
    for k in 0..30 {
        let y = r.range(wy0 + 8.0, wy1 - 8.0);
        let speed = r.range(110.0, 170.0);
        let phase = r.range(0.0, span);
        let x = (phase + time * speed).rem_euclid(span) - XMARGIN - 40.0;
        if x > deck0 - 6.0 && x < deck1 + 6.0 {
            continue;
        }
        let p = to_screen(vec2(x, y));
        let pulse = 0.5 + 0.5 * (time * 3.0 + k as f32 * 0.7).sin();
        draw_ellipse(p.x, p.y, 4.0 + pulse * 3.0, 1.4, 0.0, alpha(WHITE, 0.25 + pulse * 0.3));
    }
    // Eddies spinning off the piers, downstream of the bridge.
    for k in 0..3 {
        let t = (time * 0.6 + k as f32 * 0.33).rem_euclid(1.0);
        let p = to_screen(vec2(deck1 + 14.0 + t * 60.0, wy0 + 30.0 + k as f32 * (w - 60.0) / 2.0));
        draw_circle_lines(p.x, p.y, 3.0 + t * 9.0, 1.2, alpha(light, (1.0 - t) * 0.5));
    }
}

/// Rivers, junctions and level crossings, drawn over the baked scenery so
/// they cut cleanly through buildings and pavements.
pub fn draw_features(plan: &ChunkPlan, th: &Theme, ty: &dyn Fn(f32) -> f32) {
    let Some(f) = &plan.feature else { return };
    let mut r = Rng::from_parts(plan.index, 0xF3A7);
    let dirt = th.road_style == RoadStyle::Dirt;
    match f.kind {
        Feature::River { w } => {
            let (wy0, wy1) = (f.wy - w / 2.0, f.wy + w / 2.0);
            let (top, bot) = (ty(wy1), ty(wy0));
            // Banks: mud, sand, reeds and rocks, wider than the water.
            draw_rectangle(-XMARGIN - 40.0, top - 22.0, VW + 2.0 * XMARGIN + 80.0, w + 44.0, th.bank);
            for _ in 0..110 {
                let x = r.range(-XMARGIN, VW + XMARGIN);
                let y = if r.chance(0.5) { r.range(top - 20.0, top + 6.0) } else { r.range(bot - 6.0, bot + 20.0) };
                draw_circle(x, y, r.range(1.0, 3.0), shade(th.bank, r.range(0.6, 1.2)));
            }
            // Water with flow streaks and ripples.
            gradient_v(-XMARGIN - 40.0, top, VW + 2.0 * XMARGIN + 80.0, 14.0, shade(th.water, 0.6), th.water);
            draw_rectangle(-XMARGIN - 40.0, top + 14.0, VW + 2.0 * XMARGIN + 80.0, w - 28.0, th.water);
            gradient_v(-XMARGIN - 40.0, bot - 14.0, VW + 2.0 * XMARGIN + 80.0, 14.0, th.water, shade(th.water, 0.6));
            for _ in 0..40 {
                let y = r.range(top + 8.0, bot - 8.0);
                let x = r.range(-XMARGIN - 40.0, VW + XMARGIN);
                let len = r.range(30.0, 140.0);
                draw_line(x, y, x + len, y + r.gauss() * 2.0, 1.2, alpha(shade(th.water, 1.35), r.range(0.25, 0.6)));
            }
            for _ in 0..10 {
                let (x, y) = (r.range(0.0, VW), r.range(top + 10.0, bot - 10.0));
                draw_ellipse(x, y, r.range(6.0, 14.0), 2.0, 0.0, alpha(WHITE, 0.18));
            }
            // Darker current lines and eddies so the water reads as moving.
            for _ in 0..20 {
                let y = r.range(top + 12.0, bot - 12.0);
                let mut x = r.range(-XMARGIN - 40.0, VW + XMARGIN - 60.0);
                let len = r.range(60.0, 220.0);
                let end = x + len;
                let mut py = y;
                while x < end {
                    let ny = y + ((x * 0.05) + r.f32()).sin() * 3.0;
                    draw_line(x, py, x + 12.0, ny, 1.4, alpha(shade(th.water, 0.7), 0.5));
                    py = ny;
                    x += 12.0;
                }
            }
            for _ in 0..5 {
                let (x, y) = (r.range(0.0, VW), r.range(top + 14.0, bot - 14.0));
                draw_circle_lines(x, y, r.range(5.0, 11.0), 1.0, alpha(shade(th.water, 1.3), 0.35));
            }
            // Reeds and a rock or two on the banks, away from the bridge.
            for _ in 0..(if th.alpine { 0 } else { r.range_i(12, 24) }) {
                let x = r.range(-XMARGIN, VW + XMARGIN);
                if x > LEFT_LIMIT - 30.0 && x < RIGHT_LIMIT + 30.0 {
                    continue;
                }
                let y = if r.chance(0.5) { top - r.range(0.0, 12.0) } else { bot + r.range(0.0, 12.0) };
                for k in 0..4 {
                    let a = -0.6 + k as f32 * 0.4 + r.gauss() * 0.15;
                    draw_line(x, y, x + a.sin() * 9.0, y - a.cos().abs() * 11.0, 1.2, shade(th.foliage_light, r.range(0.8, 1.1)));
                }
            }
            for _ in 0..r.range_i(2, 5) {
                let x = r.range(0.0, VW);
                if x > LEFT_LIMIT - 30.0 && x < RIGHT_LIMIT + 30.0 {
                    continue;
                }
                let y = r.range(top + 10.0, bot - 10.0);
                draw_ellipse(x, y, r.range(6.0, 12.0), r.range(4.0, 8.0), 0.3, Color::from_hex(0x7a7570));
                draw_ellipse(x - 6.0, y, 10.0, 2.0, 0.0, alpha(WHITE, 0.3));
            }
            // Foam lines, a sand bar, and a couple of boats well away from the bridge.
            for _ in 0..8 {
                let y = r.range(top + 10.0, bot - 10.0);
                let x = r.range(-XMARGIN, VW + XMARGIN);
                draw_line(x, y, x + r.range(20.0, 60.0), y + r.gauss() * 1.0, 2.0, alpha(WHITE, 0.35));
            }
            if r.chance(0.5) {
                let x = r.range(-XMARGIN, VW + XMARGIN);
                if x < LEFT_LIMIT - 120.0 || x > RIGHT_LIMIT + 120.0 {
                    draw_ellipse(x, r.range(top + 30.0, bot - 30.0), r.range(40.0, 80.0), r.range(10.0, 18.0), r.gauss() * 0.3, shade(th.bank, 1.1));
                }
            }
            for _ in 0..(if th.alpine { 0 } else { r.range_i(1, 3) }) {
                let x = r.range(-XMARGIN + 60.0, VW + XMARGIN - 60.0);
                if x > LEFT_LIMIT - 100.0 && x < RIGHT_LIMIT + 100.0 {
                    continue;
                }
                let y = r.range(top + 24.0, bot - 24.0);
                let rot = r.range(-0.4, 0.4);
                draw_ellipse(x + 5.0, y + 6.0, 24.0, 8.0, rot, alpha(BLACK, 0.3));
                draw_ellipse(x, y, 24.0, 8.0, rot, Color::from_hex(0x6a4a2a));
                draw_ellipse(x, y, 19.0, 5.0, rot, Color::from_hex(0x9a7a4e));
                draw_rectangle_ex(x, y, 6.0, 4.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: *r.pick(&th.cloth) });
                draw_circle(x + rot.cos() * 10.0, y + rot.sin() * 10.0, 2.5, *r.pick(&th.skin));
            }
            // The bridge: deck shadow on the water, deck, surface, walkways, railings, joints.
            let (dx0, dx1) = (LEFT_LIMIT - 6.0, RIGHT_LIMIT + 6.0);
            let (dtop, dh) = (top - 30.0, w + 60.0);
            draw_rectangle(dx0 + SHADOW_OFFSET.x * 2.0, dtop + SHADOW_OFFSET.y * 2.0, dx1 - dx0, dh, alpha(BLACK, 0.3));
            let deck = if dirt { Color::from_hex(0xa8824e) } else { Color::from_hex(0x8f8c86) };
            draw_rectangle(dx0, dtop, dx1 - dx0, dh, deck);
            if dirt {
                // Plank deck.
                let mut y = dtop;
                while y < dtop + dh {
                    draw_line(dx0, y, dx1, y, 1.0, shade(deck, 0.7));
                    y += 7.0;
                }
                draw_rectangle(ROAD_X, dtop, ROAD_W, dh, alpha(th.asphalt, 0.35));
            } else {
                draw_rectangle(ROAD_X, dtop, ROAD_W, dh, th.asphalt);
                draw_rectangle(LEFT_LIMIT, dtop, PAVE_W + KERB_W + GUTTER_W, dh, shade(deck, 1.08));
                draw_rectangle(ROAD_X + ROAD_W, dtop, PAVE_W + KERB_W + GUTTER_W, dh, shade(deck, 1.08));
                draw_rectangle(ROAD_X - 3.0, dtop, 3.0, dh, shade(deck, 0.7));
                draw_rectangle(ROAD_X + ROAD_W, dtop, 3.0, dh, shade(deck, 0.7));
                // Lane dashes continue over the bridge.
                let d0 = (wy0 / 96.0).floor() as i64 - 1;
                let d1 = (wy1 / 96.0).ceil() as i64 + 1;
                for d in d0..=d1 {
                    let dy = d as f32 * 96.0;
                    for lane in 1..LANES {
                        let x = ROAD_X + LANE_W * lane as f32 - 3.0;
                        let yy = ty(dy + 48.0);
                        if yy + 48.0 > dtop && yy < dtop + dh {
                            draw_rectangle(x, yy.max(dtop), 6.0, 48.0_f32.min(dtop + dh - yy.max(dtop)), alpha(th.lane_paint, 0.8));
                        }
                    }
                }
                draw_rectangle(ROAD_X + 12.0, dtop, 5.0, dh, alpha(th.edge_paint, 0.7));
                draw_rectangle(ROAD_X + ROAD_W - 17.0, dtop, 5.0, dh, alpha(th.edge_paint, 0.7));
            }
            // Expansion joints and abutments.
            for y in [dtop + 4.0, dtop + dh - 6.0] {
                draw_rectangle(dx0, y, dx1 - dx0, 3.0, Color::from_hex(0x2a2a2e));
            }
            draw_rectangle(dx0 - 10.0, dtop - 8.0, dx1 - dx0 + 20.0, 10.0, shade(deck, 0.8));
            draw_rectangle(dx0 - 10.0, dtop + dh - 2.0, dx1 - dx0 + 20.0, 10.0, shade(deck, 0.8));
            // White parapet walls with red-and-white posts, so the bridge reads at speed.
            for x in [dx0 - 4.0, dx1 - 6.0] {
                draw_rectangle(x + 4.0, dtop + 4.0, 10.0, dh, alpha(BLACK, 0.3));
                draw_rectangle(x, dtop, 10.0, dh, Color::from_hex(0xf2efe6));
                draw_rectangle(x + 2.0, dtop, 2.0, dh, alpha(BLACK, 0.15));
                let mut y = dtop + 6.0;
                let mut k = 0;
                while y < dtop + dh - 6.0 {
                    draw_rectangle(x - 2.0, y, 14.0, 8.0, if k % 2 == 0 { Color::from_hex(0xd9302b) } else { Color::from_hex(0xf2efe6) });
                    y += 30.0;
                    k += 1;
                }
            }
            // Stone piers just outside the parapets, with a bow wave on the upstream face.
            let stone = Color::from_hex(0x8a8580);
            for x in [dx0 - 16.0, dx1 + 2.0] {
                for py in [top + 18.0, bot - 44.0] {
                    rrect(x + 4.0, py + 6.0, 14.0, 26.0, 4.0, alpha(BLACK, 0.35));
                    rrect(x, py, 14.0, 26.0, 4.0, stone);
                    rrect(x + 2.0, py + 2.0, 6.0, 22.0, 3.0, shade(stone, 1.15));
                    draw_ellipse(x - 2.0, py + 13.0, 5.0, 14.0, 0.0, alpha(WHITE, 0.4));
                }
            }
            // Warning sign on the pavement before the bridge.
            let sy = ty(wy0 - 160.0);
            if sy > 0.0 && sy < CHUNK_H {
                let sx = RIGHT_LIMIT - 44.0;
                rrect(sx - 20.0 + 4.0, sy - 20.0 + 5.0, 40.0, 40.0, 4.0, alpha(BLACK, 0.3));
                fill_convex(&[vec2(sx, sy - 22.0), vec2(sx + 24.0, sy + 18.0), vec2(sx - 24.0, sy + 18.0)], Color::from_hex(0xd9302b));
                fill_convex(&[vec2(sx, sy - 14.0), vec2(sx + 17.0, sy + 14.0), vec2(sx - 17.0, sy + 14.0)], Color::from_hex(0xf2efe6));
                draw_rectangle(sx - 8.0, sy + 2.0, 16.0, 4.0, Color::from_hex(0x1b1b1b));
                draw_rectangle(sx - 10.0, sy - 2.0, 3.0, 8.0, Color::from_hex(0x1b1b1b));
                draw_rectangle(sx + 7.0, sy - 2.0, 3.0, 8.0, Color::from_hex(0x1b1b1b));
            }
        }
        Feature::SideRoad { side, w } => {
            side_road(&mut r, th, side, f.wy, w, ty, dirt);
        }
        Feature::Crossroad { w } => {
            side_road(&mut r, th, 0, f.wy, w, ty, dirt);
            side_road(&mut r, th, 1, f.wy, w, ty, dirt);
            if !dirt {
                // Zebra crossing just before the junction.
                let zy = ty(f.wy - w / 2.0 - 40.0);
                let mut x = ROAD_X + 10.0;
                while x < ROAD_X + ROAD_W - 10.0 {
                    draw_rectangle(x, zy - 16.0, 22.0, 32.0, alpha(Color::from_hex(0xf2efe6), 0.85));
                    x += 44.0;
                }
                // Traffic lights on the near corners, and a stop line.
                draw_rectangle(ROAD_X + 8.0, zy + 24.0, ROAD_W - 16.0, 6.0, alpha(th.edge_paint, 0.9));
                for side in 0..2 {
                    let px = kerb_x(side);
                    let py = ty(f.wy - w / 2.0 - 12.0);
                    draw_circle(px + 3.0, py + 4.0, 5.0, alpha(BLACK, 0.3));
                    rrect(px - 5.0, py - 14.0, 10.0, 28.0, 3.0, Color::from_hex(0x2a2a2e));
                    draw_circle(px, py - 8.0, 3.2, Color::from_hex(0xd9302b));
                    draw_circle(px, py, 3.2, Color::from_hex(0x6a5a1a));
                    draw_circle(px, py + 8.0, 3.2, Color::from_hex(0x1f5a2a));
                }
            }
        }
        Feature::Rail => {
            let y = ty(f.wy);
            // Ballast across the sides, embedded panels across the road.
            draw_rectangle(-XMARGIN - 40.0, y - 24.0, VW + 2.0 * XMARGIN + 80.0, 48.0, Color::from_hex(0x8a857c));
            for _ in 0..180 {
                let x = r.range(-XMARGIN - 40.0, VW + XMARGIN + 40.0);
                if x > ROAD_X - 10.0 && x < ROAD_X + ROAD_W + 10.0 {
                    continue;
                }
                draw_circle(x, r.range(y - 22.0, y + 22.0), r.range(1.0, 2.2), shade(Color::from_hex(0x8a857c), r.range(0.6, 1.3)));
            }
            let mut x = -XMARGIN - 40.0;
            while x < VW + XMARGIN + 40.0 {
                if x < ROAD_X - 8.0 || x > ROAD_X + ROAD_W + 2.0 {
                    draw_rectangle(x, y - 16.0, 7.0, 32.0, Color::from_hex(0x4a3a2a));
                }
                x += 15.0;
            }
            draw_rectangle(ROAD_X - 8.0, y - 20.0, ROAD_W + 16.0, 40.0, Color::from_hex(0x3a3a3e));
            for ry in [y - 10.0, y + 10.0] {
                draw_line(-XMARGIN - 40.0, ry + 2.0, VW + XMARGIN + 40.0, ry + 2.0, 2.0, alpha(BLACK, 0.3));
                draw_line(-XMARGIN - 40.0, ry, VW + XMARGIN + 40.0, ry, 3.0, Color::from_hex(0x6a6f78));
                draw_line(-XMARGIN - 40.0, ry - 1.0, VW + XMARGIN + 40.0, ry - 1.0, 1.0, Color::from_hex(0xa8adb5));
            }
            // Stop lines and the crossbuck posts with barrier arms raised.
            draw_rectangle(ROAD_X + 8.0, y + 44.0, ROAD_W - 16.0, 5.0, alpha(th.edge_paint, 0.8));
            for side in 0..2 {
                let px = kerb_x(side);
                let out = outward(side);
                draw_circle(px + 3.0, y + 40.0 + 4.0, 5.0, alpha(BLACK, 0.3));
                draw_circle(px, y + 40.0, 5.0, Color::from_hex(0xe8e4d8));
                draw_circle(px, y + 40.0, 2.5, Color::from_hex(0xd9302b));
                // Boom arm pointing away from the road, striped.
                let len = 50.0;
                for k in 0..6 {
                    let sx = px + out * (6.0 + k as f32 * len / 6.0);
                    let col = if k % 2 == 0 { Color::from_hex(0xd9302b) } else { Color::from_hex(0xf2efe6) };
                    draw_rectangle(sx.min(sx + out * len / 6.0), y + 36.0, len / 6.0, 5.0, col);
                }
                // Crossbuck.
                let (cx, cy) = (px - out * 2.0, y + 62.0);
                draw_line(cx - 9.0, cy - 5.0, cx + 9.0, cy + 5.0, 3.0, Color::from_hex(0xf2efe6));
                draw_line(cx - 9.0, cy + 5.0, cx + 9.0, cy - 5.0, 3.0, Color::from_hex(0xf2efe6));
                draw_line(cx - 9.0, cy - 5.0, cx + 9.0, cy + 5.0, 1.0, Color::from_hex(0xd9302b));
                draw_line(cx - 9.0, cy + 5.0, cx + 9.0, cy - 5.0, 1.0, Color::from_hex(0xd9302b));
            }
        }
    }
}

fn side_road(r: &mut Rng, th: &Theme, side: usize, wy: f32, w: f32, ty: &dyn Fn(f32) -> f32, dirt: bool) {
    let top = ty(wy + w / 2.0);
    let (x0, x1) = if side == 0 { (-XMARGIN - 40.0, ROAD_X + 20.0) } else { (ROAD_X + ROAD_W - 20.0, VW + XMARGIN + 40.0) };
    let out = outward(side);
    // Pavement strips either side of the mouth, then the carriageway.
    draw_rectangle(x0, top - 26.0, x1 - x0, w + 52.0, th.pavement);
    draw_rectangle(x0, top, x1 - x0, w, th.asphalt);
    if dirt {
        for _ in 0..30 {
            draw_circle(r.range(x0, x1), r.range(top, top + w), r.range(0.8, 2.2), shade(th.asphalt, r.range(0.6, 1.3)));
        }
        for off in [w * 0.3, w * 0.7] {
            draw_rectangle(x0, top + off - 6.0, x1 - x0, 12.0, alpha(shade(th.asphalt, 0.78), 0.5));
        }
    } else {
        // Kerbs along the side road, a centre line, a stop line at the mouth.
        for ky in [top - 4.0, top + w] {
            draw_rectangle(x0, ky, x1 - x0, 4.0, th.kerb_a);
            draw_rectangle(x0, ky + if ky < top { 3.0 } else { 0.0 }, x1 - x0, 1.0, alpha(BLACK, 0.35));
        }
        let mut x = x0;
        while x < x1 - 40.0 {
            draw_rectangle(x, top + w / 2.0 - 2.5, 24.0, 5.0, alpha(th.lane_paint, 0.7));
            x += 48.0;
        }
        let sx = if side == 0 { ROAD_X - GUTTER_W - KERB_W - PAVE_W - 8.0 } else { ROAD_X + ROAD_W + GUTTER_W + KERB_W + PAVE_W + 3.0 };
        draw_rectangle(sx, top + 4.0, 5.0, w - 8.0, alpha(th.edge_paint, 0.85));
        // Give-way triangles.
        for k in 0..((w - 10.0) / 22.0) as i32 {
            let yy = top + 8.0 + k as f32 * 22.0;
            let bx = sx + out * -1.0 * 10.0;
            fill_convex(&[vec2(bx, yy), vec2(bx, yy + 14.0), vec2(bx - out * 12.0, yy + 7.0)], alpha(th.edge_paint, 0.85));
        }
    }
    // Worn tyre marks where traffic turns in.
    soft_ellipse(if side == 0 { ROAD_X + 30.0 } else { ROAD_X + ROAD_W - 30.0 }, top + w / 2.0, 50.0, w * 0.45, alpha(BLACK, 0.12), 2);
    // Open up the main road edge: no edge line across the mouth, and a dashed
    // give-way line across it instead.
    draw_rectangle(if side == 0 { ROAD_X } else { ROAD_X + ROAD_W - 20.0 }, top, 20.0, w, th.asphalt);
    if !dirt {
        let gx = if side == 0 { ROAD_X + 6.0 } else { ROAD_X + ROAD_W - 10.0 };
        let mut yy = top + 4.0;
        while yy < top + w - 4.0 {
            draw_rectangle(gx, yy, 4.0, 10.0, alpha(th.edge_paint, 0.9));
            yy += 16.0;
        }
    }
    // A direction signpost on the far corner.
    let sx = frontage_x(side) - out * 18.0;
    let sy = top - 22.0;
    rrect(sx - 30.0 + 3.0, sy - 9.0 + 4.0, 60.0, 18.0, 2.0, alpha(BLACK, 0.3));
    rrect(sx - 30.0, sy - 9.0, 60.0, 18.0, 2.0, Color::from_hex(0x1f6f3a));
    rrect(sx - 28.0, sy - 7.0, 56.0, 14.0, 1.5, Color::from_hex(0x2f8f5a));
    let (ax0, ax1) = if side == 0 { (sx + 20.0, sx - 24.0) } else { (sx - 20.0, sx + 24.0) };
    draw_line(ax0, sy, ax1, sy, 3.0, Color::from_hex(0xf5f0e6));
    fill_convex(&[vec2(ax1 + out * 4.0, sy), vec2(ax1 - out * 4.0, sy - 5.0), vec2(ax1 - out * 4.0, sy + 5.0)], Color::from_hex(0xf5f0e6));
    for k in 0..3 {
        draw_rectangle(sx - 10.0 + k as f32 * 7.0 - out * 6.0, sy - 2.0, 5.0, 4.0, Color::from_hex(0xf5f0e6));
    }
    draw_circle(sx, sy + 14.0, 3.0, Color::from_hex(0x4a4a50));
}

fn weighted<T: Copy>(r: &mut Rng, table: &[(T, u32)]) -> T {
    let total: u32 = table.iter().map(|(_, w)| w).sum();
    let mut roll = (r.next_u64() % total.max(1) as u64) as u32;
    for (item, w) in table {
        if roll < *w {
            return *item;
        }
        roll -= w;
    }
    table[0].0
}

// ---------------------------------------------------------------------------
// Baking into the chunk texture
// ---------------------------------------------------------------------------

pub fn bake(plan: &ChunkPlan, th: &Theme, font: &Font, ty: &dyn Fn(f32) -> f32) {
    for lot in &plan.lots {
        draw_lot(lot, th, font, ty);
    }
    for k in &plan.kerb {
        draw_kerb_item(k, th, ty);
    }
    draw_pole_shadows_and_poles(plan, ty, th.wires);
    if let Some((wy, _)) = plan.bunting {
        let y = ty(wy) + SHADOW_OFFSET.y * 2.5;
        let mut x = ROAD_X - 20.0 + SHADOW_OFFSET.x * 2.5;
        while x < ROAD_X + ROAD_W + 20.0 {
            draw_rectangle(x, y, 7.0, 6.0, alpha(BLACK, 0.16));
            x += 26.0;
        }
    }
    if let Some((wy, _, _)) = plan.banner {
        draw_rectangle(ROAD_X - 24.0 + SHADOW_OFFSET.x * 2.5, ty(wy) - 13.0 + SHADOW_OFFSET.y * 2.5, ROAD_W + 48.0, 26.0, alpha(BLACK, 0.22));
    }
}

fn draw_lot(lot: &Lot, th: &Theme, font: &Font, ty: &dyn Fn(f32) -> f32) {
    let mut r = Rng::new(lot.seed);
    let side = lot.side;
    let out = outward(side);
    let front = frontage_x(side) + out * lot.setback;
    let (bx0, bx1) = if side == 0 { (-XMARGIN - 40.0, front) } else { (front, VW + XMARGIN + 40.0) };
    let by = ty(lot.wy1);
    let bh = lot.wy1 - lot.wy0;

    // Alley or gap beyond this lot (further up the road).
    if lot.alley > 0.5 {
        let ay = ty(lot.wy1 + lot.alley);
        let (ax0, ax1) = if side == 0 { (-XMARGIN - 40.0, frontage_x(0)) } else { (frontage_x(1), VW + XMARGIN + 40.0) };
        if lot.alley > 20.0 {
            draw_rectangle(ax0, ay, ax1 - ax0, lot.alley, th.alley);
            // Drain line down the middle and a puddle.
            let mid = ay + lot.alley / 2.0;
            draw_line(ax0, mid, ax1, mid, 2.0, shade(th.alley, 0.7));
            let px = r.range(ax0.max(10.0), ax1.min(VW - 10.0));
            soft_ellipse(px, mid + r.gauss() * 4.0, r.range(8.0, 16.0), r.range(4.0, 7.0), Color::new(0.25, 0.28, 0.33, 0.6), 2);
            let (gx, gy) = (frontage_x(side) - out * r.range(8.0, 30.0), ay + lot.alley / 2.0 + r.gauss() * 3.0);
            if !th.alpine {
                garbage_heap(&mut r, gx, gy, th, 0.8);
            }
            // Shade from the neighbouring walls.
            gradient_v(ax0, ay, ax1 - ax0, lot.alley * 0.5, alpha(BLACK, 0.0), alpha(BLACK, 0.3));
        } else {
            draw_rectangle(ax0, ay, ax1 - ax0, lot.alley, shade(th.alley, 0.55));
        }
    }

    // Courtyard with a compound wall for set-back lots.
    if lot.setback > 0.0 {
        let (cx0, cx1) = if side == 0 { (front, frontage_x(0)) } else { (frontage_x(1), front) };
        draw_rectangle(cx0, by, cx1 - cx0, bh, shade(th.ground, 1.08));
        for _ in 0..r.range_i(2, 5) {
            draw_circle(r.range(cx0 + 4.0, cx1 - 4.0), r.range(by + 4.0, by + bh - 4.0), r.range(1.0, 2.5), shade(th.ground, 0.7));
        }
        if th.rural {
            // Brush fence: a dotted line of sticks with a gap.
            let fx = if side == 0 { frontage_x(0) - 4.0 } else { frontage_x(1) + 2.0 };
            let gate_y = by + r.range(14.0, (bh - 30.0).max(14.0));
            let mut yy = by;
            while yy < by + bh {
                if (yy - gate_y).abs() > 10.0 {
                    draw_line(fx, yy, fx + r.gauss() * 1.5, yy + 5.0, 1.6, Color::from_hex(0x5a4028));
                }
                yy += 6.0;
            }
            if r.chance(0.6) {
                let (tx, tyy, trad) = (r.range(cx0 + 12.0, cx1 - 12.0), r.range(by + 16.0, by + bh - 16.0), r.range(14.0, 22.0));
                tree(&mut r, tx, tyy, trad, th);
            }
        } else {
        // Wall along the pavement with a gate gap.
        let wall_col = *r.pick(&th.roof_paint);
        let wx = if side == 0 { frontage_x(0) - 6.0 } else { frontage_x(1) };
        let gate_y = by + r.range(14.0, (bh - 30.0).max(14.0));
        rrect(wx + 3.0, by + 4.0, 6.0, bh, 1.0, alpha(BLACK, 0.3));
        draw_rectangle(wx, by, 6.0, (gate_y - by).max(0.0), wall_col);
        draw_rectangle(wx, gate_y + 16.0, 6.0, (by + bh - gate_y - 16.0).max(0.0), wall_col);
        draw_rectangle(wx, gate_y, 6.0, 16.0, Color::from_hex(0x3b3a40));
        // A tree in the courtyard.
        if r.chance(0.6) {
            let (tx, tyy, trad) = (r.range(cx0 + 12.0, cx1 - 12.0), r.range(by + 16.0, by + bh - 16.0), r.range(14.0, 22.0));
            tree(&mut r, tx, tyy, trad, th);
        }
        }
    }

    if lot.vacant {
        if th.alpine {
            alpine_plot(&mut r, th, bx0, by, bx1, bh, side, lot.wy0);
        } else if th.jungle {
            jungle_plot(&mut r, th, bx0, by, bx1, bh, side);
        } else {
            bush_plot(&mut r, th, bx0, by, bx1, bh);
        }
        return;
    }
    if th.rural {
        // A homestead sits in the bush: the plot is bush first, then the buildings.
        if th.jungle {
            jungle_plot(&mut r, th, bx0, by, bx1, bh, side);
            // A cleared yard around the hut.
            let (cx0, cx1) = if side == 0 { (front - 150.0, front) } else { (front, front + 150.0) };
            draw_rectangle(cx0, by, cx1 - cx0, bh, shade(th.pavement, 1.05));
        } else if th.alpine {
            alpine_plot(&mut r, th, bx0, by, bx1, bh, side, lot.wy0);
            // Nothing gets built on the rock face above the road.
            if uphill_side(lot.wy0) == side {
                return;
            }
        } else {
            bush_plot(&mut r, th, bx0, by, bx1, bh);
        }
    }

    // Several buildings per lot, from the back of the strip to the frontage,
    // so the front block (the shop) is drawn last and on top.
    let bw = bx1 - bx0;
    if th.rural {
        // Homestead: a hut or shack set back in its yard, not a strip of shops.
        let (w, h) = if th.alpine {
            (r.range(100.0, 160.0).min(bw - 10.0), r.range(80.0, 130.0).min(bh - 10.0))
        } else {
            (r.range(70.0, 130.0).min(bw - 10.0), r.range(60.0, 110.0).min(bh - 10.0))
        };
        let x = if side == 0 { bx1 - w - r.range(0.0, 20.0) } else { bx0 + r.range(0.0, 20.0) };
        let y = by + r.range(0.0, bh - h);
        draw_building(&mut r, th, font, x, y, w, h, side, lot.roof, lot.floors);
        if let Some((kind, wy)) = lot.stall {
            if lot.stall_wrecked {
                debris_pile(&mut r, outer_x(side), ty(wy), th, 1.0);
            } else {
                draw_stall(&mut r, kind, outer_x(side), ty(wy), th);
            }
        }
        return;
    }
    let n_blocks = if bw > 160.0 { r.range_i(1, 3) } else { 1 };
    let mut cuts = vec![0.0f32];
    for _ in 1..n_blocks {
        cuts.push(r.range(0.25, 0.75));
    }
    cuts.sort_by(|a, b| a.partial_cmp(b).unwrap());
    cuts.push(1.0);
    // Walk from the far edge toward the frontage.
    for i in 0..n_blocks as usize {
        let (t0, t1) = (cuts[i], cuts[i + 1]);
        let (x0, x1) = if side == 0 { (bx0 + bw * t0, bx0 + bw * t1) } else { (bx1 - bw * t1, bx1 - bw * t0) };
        let is_front = i + 1 == n_blocks as usize;
        let roof = if is_front { lot.roof } else { *r.pick(&[Roof::Concrete, Roof::Painted, Roof::Tin, Roof::Tarp, Roof::Tile]) };
        let floors = if is_front { lot.floors } else { (lot.floors + r.range_i(-1, 1)).clamp(1, 4) };
        // Rear blocks may be shallower than the lot, leaving a gap.
        let (y, h) = if is_front || r.chance(0.5) { (by, bh) } else {
            let hh = bh * r.range(0.6, 0.9);
            (by + r.range(0.0, bh - hh), hh)
        };
        draw_building(&mut r, th, font, x0, y, x1 - x0, h, side, roof, floors);
    }
    if let Some((kx, ky, _)) = lot.kite {
        crate::actors::draw_person(kx, ty(ky), outward(side) * -std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_2, 0.0, Color::from_hex(0xf5f0e6), *r.pick(&th.skin), 0.95);
    }

    // Awning over the pavement's outer zone.
    if lot.awning && bh > 40.0 {
        let depth = r.range(20.0, 30.0);
        let len = bh * r.range(0.5, 0.9);
        let ay = by + r.range(4.0, bh - len - 4.0);
        let ax = if side == 0 { frontage_x(0) } else { frontage_x(1) - depth };
        let ca = *r.pick(&th.awning);
        let mut cb = *r.pick(&th.awning);
        if cb == ca {
            cb = Color::from_hex(0xf5f0e6);
        }
        rrect(ax + SHADOW_OFFSET.x * 0.9, ay + SHADOW_OFFSET.y * 0.9, depth, len, 2.0, alpha(BLACK, 0.3));
        let mut yy = ay;
        let mut i = 0;
        while yy < ay + len {
            let h = (ay + len - yy).min(10.0);
            draw_rectangle(ax, yy, depth, h, if i % 2 == 0 { ca } else { cb });
            yy += 10.0;
            i += 1;
        }
        // Scalloped front edge and a fold highlight.
        let edge_x = if side == 0 { ax + depth } else { ax };
        draw_line(edge_x, ay, edge_x, ay + len, 2.0, alpha(BLACK, 0.35));
        draw_line(ax + depth * 0.5, ay, ax + depth * 0.5, ay + len, 1.0, alpha(WHITE, 0.18));
    }

    // Sign plate along the roof edge at the frontage.
    if let Some(name_idx) = lot.name {
        if bh > 50.0 && lot.setback == 0.0 {
            let name = th.shop_names[name_idx];
            let len = (bh - 16.0).min(110.0);
            let sy = by + (bh - len) / 2.0;
            let sw = 15.0;
            let sx = if side == 0 { frontage_x(0) - sw - 3.0 } else { frontage_x(1) + 3.0 };
            let col = *r.pick(&th.sign_colors);
            let text_col = if col.r + col.g + col.b > 1.8 { Color::from_hex(0x1b1b1b) } else { Color::from_hex(0xfff6e5) };
            rrect(sx + 3.0, sy + 4.0, sw, len, 2.0, alpha(BLACK, 0.35));
            rrect(sx, sy, sw, len, 2.0, shade(col, 0.6));
            rrect(sx + 1.5, sy + 1.5, sw - 3.0, len - 3.0, 1.5, col);
            let dims = measure_text(name, Some(font), 10, 1.0);
            if dims.width < len - 10.0 {
                let origin_y = sy + len / 2.0 + dims.width / 2.0;
                draw_text_ex(
                    name,
                    sx + sw / 2.0 + 4.0,
                    origin_y,
                    TextParams { font: Some(font), font_size: 10, color: text_col, rotation: -std::f32::consts::FRAC_PI_2, ..Default::default() },
                );
            } else {
                fake_script(&mut r, sx + sw / 2.0, sy + 6.0, len - 12.0, 6.0, text_col, true);
            }
        }
    }

    // Goods or a stall on the pavement in front of the shop.
    if let Some((kind, wy)) = lot.stall {
        if lot.stall_wrecked {
            debris_pile(&mut r, outer_x(side), ty(wy), th, 1.0);
        } else {
            draw_stall(&mut r, kind, outer_x(side), ty(wy), th);
        }
    }
}

fn draw_building(r: &mut Rng, th: &Theme, font: &Font, bx: f32, by: f32, bw: f32, bh: f32, side: usize, roof: Roof, floors: i32) {
    let hf = floors as f32;
    let e = 2.0 + hf * 1.6;
    let so = SHADOW_OFFSET * (0.5 + hf * 0.4);
    rrect(bx + so.x, by + so.y, bw, bh, 2.0, alpha(BLACK, 0.34));
    let base = match roof {
        Roof::Concrete | Roof::Dome | Roof::Billboard => *r.pick(&th.roof_concrete),
        Roof::Painted => *r.pick(&th.roof_paint),
        Roof::Tin => *r.pick(&th.tin),
        Roof::Tile => th.tile,
        Roof::Tarp => *r.pick(&th.tarp),
        Roof::Thatch => th.thatch,
        Roof::Container => *r.pick(&th.awning),
        Roof::Chalet => th.tile,
    };
    // Visible wall faces on the side away from the sun.
    let wall = if roof == Roof::Painted { shade(base, 0.6) } else { shade(*r.pick(&th.roof_paint), 0.62) };
    let _ = side;
    if roof == Roof::Thatch {
        // Round hut: a cone of straw seen from above, on a swept dirt yard.
        draw_rectangle(bx, by, bw, bh, shade(th.ground, 1.06));
        let rad = (bw.min(bh) * 0.42).min(44.0);
        let (cx, cy) = (bx + bw / 2.0, by + bh / 2.0);
        draw_circle(cx + so.x, cy + so.y, rad, alpha(BLACK, 0.34));
        draw_circle(cx, cy, rad + 3.0, shade(base, 0.55));
        for i in 0..6 {
            let t = i as f32 / 6.0;
            draw_circle(cx - t * rad * 0.25, cy - t * rad * 0.25, rad * (1.0 - t * 0.85), mix(shade(base, 0.75), shade(base, 1.2), t));
        }
        for k in 0..18 {
            let a = k as f32 / 18.0 * std::f32::consts::TAU;
            draw_line(cx, cy, cx + a.cos() * rad, cy + a.sin() * rad, 1.0, alpha(shade(base, 0.5), 0.45));
        }
        draw_circle(cx, cy, 2.5, shade(base, 0.4));
        // A second smaller hut and a fence if there is room.
        if bw > 120.0 && bh > 90.0 {
            let (hx, hy) = (bx + bw * 0.22, by + bh * 0.3);
            draw_circle(hx + so.x * 0.7, hy + so.y * 0.7, rad * 0.55, alpha(BLACK, 0.3));
            draw_circle(hx, hy, rad * 0.58, shade(base, 0.6));
            draw_circle(hx - 3.0, hy - 3.0, rad * 0.42, base);
        }
        draw_rectangle_lines(bx + 1.0, by + 1.0, bw - 2.0, bh - 2.0, 2.0, alpha(shade(th.ground, 0.6), 0.6));
        return;
    }
    draw_rectangle(bx + e, by + e, bw, bh, wall);
    draw_rectangle(bx, by, bw, bh, base);
    // Crisp edge so neighbouring roofs read as separate buildings.
    draw_rectangle_lines(bx, by, bw, bh, 1.5, alpha(BLACK, 0.35));

    match roof {
        Roof::Concrete | Roof::Painted | Roof::Dome | Roof::Billboard => {
            draw_rectangle_lines(bx + 1.0, by + 1.0, bw - 2.0, bh - 2.0, 4.0, shade(base, 1.12));
            draw_rectangle_lines(bx + 4.0, by + 4.0, bw - 8.0, bh - 8.0, 1.0, shade(base, 0.72));
            for _ in 0..r.range_i(1, 4) {
                soft_ellipse(r.range(bx + 10.0, bx + bw - 10.0), r.range(by + 8.0, by + bh - 8.0), r.range(8.0, 26.0), r.range(4.0, 10.0), Color::new(0.0, 0.0, 0.0, 0.16), 2);
            }
            let area = bw * bh;
            let n = ((area / 3200.0) as i32).clamp(1, 14);
            for _ in 0..n {
                roof_item(r, th, bx + 10.0, by + 10.0, bw - 20.0, bh - 20.0, base);
            }
            if bw > 50.0 && bh > 50.0 && r.chance(0.22) {
                for _ in 0..r.range_i(1, 3) {
                    let (px, py) = (r.range(bx + 12.0, bx + bw - 12.0), r.range(by + 12.0, by + bh - 12.0));
                    let (shirt, skin) = (*r.pick(&th.cloth), *r.pick(&th.skin));
                    crate::actors::draw_person(px, py, r.range(0.0, 6.28), 0.0, shirt, skin, 0.9);
                }
            }
            if roof == Roof::Dome && bw > 50.0 && bh > 50.0 {
                dome(r, bx + bw / 2.0, by + bh / 2.0, bw.min(bh) * 0.3);
            }
            if roof == Roof::Billboard && bw > 110.0 && bh > 60.0 {
                billboard(r, th, font, bx + bw * 0.15, by + bh * 0.3, bw * 0.7, bh * 0.4);
            }
        }
        Roof::Thatch => {}
        Roof::Chalet => {
            // Steep gable under deep snow: two planes split along the long
            // axis, the sunward one bright, a bare timber ridge and eaves.
            let horizontal = bw >= bh;
            let lit = Color::from_hex(0xf7f9fb);
            let dim = Color::from_hex(0xdbe4ec);
            let rim = 4.0;
            if horizontal {
                draw_rectangle(bx + rim, by + rim, bw - 2.0 * rim, bh / 2.0 - rim, lit);
                draw_rectangle(bx + rim, by + bh / 2.0, bw - 2.0 * rim, bh / 2.0 - rim, dim);
                draw_line(bx, by + bh / 2.0, bx + bw, by + bh / 2.0, 3.0, shade(base, 0.6));
            } else {
                draw_rectangle(bx + rim, by + rim, bw / 2.0 - rim, bh - 2.0 * rim, lit);
                draw_rectangle(bx + bw / 2.0, by + rim, bw / 2.0 - rim, bh - 2.0 * rim, dim);
                draw_line(bx + bw / 2.0, by, bx + bw / 2.0, by + bh, 3.0, shade(base, 0.6));
            }
            // Snow slumping over the eaves, and drips of roof showing through.
            for _ in 0..r.range_i(4, 8) {
                draw_circle(r.range(bx + rim, bx + bw - rim), r.range(by + rim, by + bh - rim), r.range(3.0, 7.0), alpha(WHITE, 0.9));
            }
            for _ in 0..r.range_i(2, 5) {
                let (sx, sy) = (r.range(bx + 8.0, bx + bw - 8.0), r.range(by + 6.0, by + bh - 6.0));
                draw_line(sx, sy, sx + r.gauss() * 3.0, sy + r.range(4.0, 9.0), 1.5, alpha(shade(base, 0.8), 0.7));
            }
            draw_rectangle_lines(bx + 1.0, by + 1.0, bw - 2.0, bh - 2.0, 2.0, alpha(shade(base, 0.7), 0.9));
            // Chimney with a thread of smoke.
            let (chx, chy) = (bx + bw * r.range(0.25, 0.75), by + bh * r.range(0.3, 0.7));
            draw_rectangle(chx - 4.0, chy - 4.0, 8.0, 8.0, Color::from_hex(0x6a6058));
            draw_rectangle(chx - 2.5, chy - 2.5, 5.0, 5.0, Color::from_hex(0x2a2520));
            for i in 0..4 {
                let t = i as f32;
                draw_circle(chx + 6.0 + t * 7.0, chy - 6.0 - t * 5.0, 3.0 + t * 1.5, alpha(WHITE, 0.4 - t * 0.08));
            }
            // Balcony rail and firewood against the shaded wall.
            if bw > 60.0 {
                let (fx, fy) = (bx + e + 6.0, by + bh + e - 5.0);
                draw_line(bx + e, by + bh + e - 2.0, bx + bw + e, by + bh + e - 2.0, 1.5, Color::from_hex(0x3a2a1a));
                for i in 0..6 {
                    draw_circle(fx + i as f32 * 5.0, fy, 2.2, Color::from_hex(0x9a7a4e));
                }
            }
        }
        Roof::Container => {
            // Corrugated steel box: ribs along the long axis, a door end, stencil marks.
            let horizontal = bw >= bh;
            let n = if horizontal { (bh / 5.0) as i32 } else { (bw / 5.0) as i32 };
            for i in 0..n {
                let o = 2.0 + i as f32 * 5.0;
                if horizontal {
                    draw_line(bx, by + o, bx + bw, by + o, 1.2, shade(base, if i % 2 == 0 { 0.8 } else { 1.1 }));
                } else {
                    draw_line(bx + o, by, bx + o, by + bh, 1.2, shade(base, if i % 2 == 0 { 0.8 } else { 1.1 }));
                }
            }
            draw_rectangle_lines(bx + 3.0, by + 3.0, bw - 6.0, bh - 6.0, 2.0, shade(base, 0.6));
            for _ in 0..r.range_i(1, 4) {
                soft_ellipse(r.range(bx + 8.0, bx + bw - 8.0), r.range(by + 8.0, by + bh - 8.0), r.range(5.0, 12.0), r.range(3.0, 7.0), Color::new(0.5, 0.25, 0.1, 0.45), 2);
            }
            draw_rectangle(bx + bw * 0.3, by + bh * 0.4, bw * 0.4, bh * 0.2, alpha(WHITE, 0.35));
        }
        Roof::Tin => {
            let mut y = by + 2.0;
            let mut i = 0;
            while y < by + bh - 1.0 {
                draw_line(bx, y, bx + bw, y, 1.0, if i % 5 == 0 { shade(base, 0.65) } else { shade(base, 0.85) });
                y += 4.0;
                i += 1;
            }
            // Sheet seams across.
            let mut x = bx + r.range(20.0, 40.0);
            while x < bx + bw {
                draw_line(x, by, x, by + bh, 1.0, shade(base, 1.15));
                x += r.range(26.0, 40.0);
            }
            for _ in 0..r.range_i(1, 5) {
                soft_ellipse(r.range(bx + 6.0, bx + bw - 6.0), r.range(by + 6.0, by + bh - 6.0), r.range(5.0, 14.0), r.range(3.0, 8.0), Color::new(0.63, 0.32, 0.18, 0.5), 2);
            }
            for _ in 0..r.range_i(2, 6) {
                let (x, y) = (r.range(bx + 6.0, bx + bw - 6.0), r.range(by + 6.0, by + bh - 6.0));
                if r.chance(0.4) {
                    draw_circle(x + 1.5, y + 2.0, 5.0, alpha(BLACK, 0.3));
                    draw_circle(x, y, 5.0, Color::from_hex(0x1c1c1e));
                    draw_circle(x, y, 2.4, shade(base, 0.9));
                } else {
                    draw_circle(x + 1.0, y + 1.5, 3.0, alpha(BLACK, 0.3));
                    draw_circle(x, y, 3.0, Color::from_hex(0x6f6a62));
                }
            }
        }
        Roof::Tile => {
            let horizontal = bw >= bh;
            let lit = shade(base, 1.12);
            let dark = shade(base, 0.8);
            if horizontal {
                draw_rectangle(bx, by, bw, bh / 2.0, lit);
                draw_rectangle(bx, by + bh / 2.0, bw, bh / 2.0, dark);
                let mut y = by + 3.0;
                while y < by + bh {
                    draw_line(bx, y, bx + bw, y, 1.0, shade(base, 0.6));
                    y += 5.0;
                }
                draw_line(bx, by + bh / 2.0, bx + bw, by + bh / 2.0, 2.5, shade(base, 0.5));
            } else {
                draw_rectangle(bx, by, bw / 2.0, bh, lit);
                draw_rectangle(bx + bw / 2.0, by, bw / 2.0, bh, dark);
                let mut x = bx + 3.0;
                while x < bx + bw {
                    draw_line(x, by, x, by + bh, 1.0, shade(base, 0.6));
                    x += 5.0;
                }
                draw_line(bx + bw / 2.0, by, bx + bw / 2.0, by + bh, 2.5, shade(base, 0.5));
            }
            for _ in 0..r.range_i(0, 3) {
                soft_ellipse(r.range(bx + 6.0, bx + bw - 6.0), r.range(by + 6.0, by + bh - 6.0), r.range(5.0, 12.0), r.range(3.0, 6.0), Color::new(0.2, 0.3, 0.15, 0.45), 2);
            }
        }
        Roof::Tarp => {
            for _ in 0..r.range_i(1, 4) {
                let w = r.range(16.0, bw * 0.5);
                let h = r.range(16.0, bh * 0.5);
                let x = r.range(bx, bx + bw - w);
                let y = r.range(by, by + bh - h);
                draw_rectangle(x, y, w, h, *r.pick(&th.tarp));
            }
            for _ in 0..r.range_i(3, 7) {
                let x = r.range(bx + 4.0, bx + bw - 4.0);
                let y = r.range(by + 4.0, by + bh - 4.0);
                draw_line(x, y, x + r.gauss() * 18.0, y + r.gauss() * 10.0, 1.2, alpha(WHITE, 0.22));
            }
            let mut x = bx + r.range(10.0, 30.0);
            while x < bx + bw {
                draw_line(x, by, x + r.gauss() * 4.0, by + bh, 1.0, alpha(BLACK, 0.35));
                x += r.range(24.0, 44.0);
            }
            for _ in 0..r.range_i(3, 8) {
                draw_circle(r.range(bx + 3.0, bx + bw - 3.0), r.range(by + 3.0, by + bh - 3.0), r.range(1.8, 3.2), Color::from_hex(0x3a3630));
            }
        }
    }
}

fn roof_item(r: &mut Rng, th: &Theme, x0: f32, y0: f32, w: f32, h: f32, base: Color) {
    if w < 20.0 || h < 20.0 {
        return;
    }
    let x = r.range(x0 + 8.0, x0 + w - 8.0);
    let y = r.range(y0 + 8.0, y0 + h - 8.0);
    let sh = SHADOW_OFFSET * 0.45;
    match r.range_i(0, 8) {
        0 | 1 => {
            // Water tank, black or blue.
            draw_circle(x + sh.x, y + sh.y, 9.0, alpha(BLACK, 0.35));
            let col = if r.chance(0.5) { Color::from_hex(0x1c1c20) } else { Color::from_hex(0x2b5aa6) };
            draw_circle(x, y, 9.0, col);
            draw_circle_lines(x, y, 6.5, 1.0, shade(col, 1.6));
            draw_circle(x - 3.0, y - 3.0, 2.2, alpha(WHITE, 0.35));
        }
        2 => {
            // Stairwell box, taller than the roof.
            let (sw, shh) = (18.0, 22.0);
            rrect(x + sh.x * 1.6, y + sh.y * 1.6, sw, shh, 1.0, alpha(BLACK, 0.35));
            draw_rectangle(x + 3.0, y + 3.0, sw, shh, shade(base, 0.6));
            draw_rectangle(x, y, sw, shh, shade(base, 1.05));
            draw_rectangle(x + 6.0, y + shh - 5.0, 6.0, 5.0, Color::from_hex(0x2a2a2e));
        }
        3 => {
            // Satellite dish.
            draw_circle(x + sh.x * 0.6, y + sh.y * 0.6, 6.0, alpha(BLACK, 0.3));
            draw_circle(x, y, 6.0, Color::from_hex(0xd8d8d8));
            draw_circle(x, y, 4.0, Color::from_hex(0xb4b4b8));
            draw_line(x, y, x + 5.0, y + 5.0, 1.2, Color::from_hex(0x444));
            draw_circle(x + 5.0, y + 5.0, 1.3, Color::from_hex(0x222));
        }
        4 => {
            // Laundry line.
            let len = r.range(24.0, (w - 16.0).max(24.0));
            let x1 = (x + len).min(x0 + w - 4.0);
            draw_line(x, y, x1, y, 1.0, Color::from_hex(0x2a2a2a));
            let n = ((x1 - x) / 8.0) as i32;
            for i in 0..n {
                let cx = x + 4.0 + i as f32 * 8.0;
                let col = *r.pick(&th.cloth);
                let (cw, ch) = (5.0, r.range(6.0, 10.0));
                draw_rectangle(cx - cw / 2.0 + sh.x * 0.4, y + 1.0 + sh.y * 0.4, cw, ch, alpha(BLACK, 0.25));
                draw_rectangle(cx - cw / 2.0, y + 1.0, cw, ch, col);
            }
        }
        5 => {
            // Tarp weighed down with stones.
            let (tw, thh) = (r.range(16.0, 36.0), r.range(16.0, 30.0));
            let col = *r.pick(&th.tarp);
            rrect(x - tw / 2.0, y - thh / 2.0, tw, thh, 2.0, col);
            for _ in 0..3 {
                let lx = r.range(x - tw / 2.0 + 2.0, x + tw / 2.0 - 2.0);
                draw_line(lx, y - thh / 2.0 + 2.0, lx + r.gauss() * 6.0, y + thh / 2.0 - 2.0, 1.0, alpha(WHITE, 0.25));
            }
            for (cx, cy) in [(x - tw / 2.0 + 3.0, y - thh / 2.0 + 3.0), (x + tw / 2.0 - 3.0, y - thh / 2.0 + 3.0), (x - tw / 2.0 + 3.0, y + thh / 2.0 - 3.0), (x + tw / 2.0 - 3.0, y + thh / 2.0 - 3.0)] {
                draw_circle(cx, cy, 2.2, Color::from_hex(0x3a3630));
            }
        }
        6 => {
            // Solar water heater.
            rrect(x - 8.0 + sh.x, y - 12.0 + sh.y, 16.0, 24.0, 1.0, alpha(BLACK, 0.3));
            draw_rectangle(x - 8.0, y - 12.0, 16.0, 24.0, Color::from_hex(0x1f2f4f));
            for i in 0..4 {
                draw_line(x - 8.0, y - 12.0 + i as f32 * 6.0, x + 8.0, y - 12.0 + i as f32 * 6.0, 1.0, Color::from_hex(0x3b5a8a));
            }
            draw_line(x - 2.0, y - 12.0, x - 2.0, y + 12.0, 1.0, Color::from_hex(0x3b5a8a));
            draw_circle(x + 12.0, y - 6.0, 4.0, Color::from_hex(0x1c1c20));
        }
        7 => {
            // Potted plants.
            for _ in 0..r.range_i(3, 6) {
                let (px, py) = (x + r.gauss() * 10.0, y + r.gauss() * 6.0);
                draw_circle(px, py, 3.6, Color::from_hex(0xa0522d));
                draw_circle(px - 0.5, py - 0.5, 3.0, th.foliage);
                draw_circle(px - 1.2, py - 1.2, 1.3, th.foliage_light);
            }
        }
        _ => {
            // AC unit and pigeons.
            rrect(x - 5.0 + sh.x, y - 4.0 + sh.y, 10.0, 8.0, 1.0, alpha(BLACK, 0.3));
            draw_rectangle(x - 5.0, y - 4.0, 10.0, 8.0, Color::from_hex(0x9c9c9c));
            draw_circle(x, y, 2.6, Color::from_hex(0x6a6a6a));
            for _ in 0..r.range_i(3, 7) {
                draw_circle(x + r.gauss() * 16.0, y + r.gauss() * 12.0, 1.4, Color::from_hex(0x8a8a90));
            }
        }
    }
}

fn dome(r: &mut Rng, cx: f32, cy: f32, rad: f32) {
    let _ = r;
    draw_circle(cx + SHADOW_OFFSET.x * 0.8, cy + SHADOW_OFFSET.y * 0.8, rad, alpha(BLACK, 0.35));
    let base = Color::from_hex(0xead9b0);
    let steps = 6;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let rr = rad * (1.0 - t * 0.85);
        let off = t * rad * 0.35;
        draw_circle(cx - off, cy - off, rr, mix(shade(base, 0.62), shade(base, 1.12), t));
    }
    draw_circle(cx - rad * 0.3, cy - rad * 0.3, 2.5, Color::from_hex(0xf2c230));
    // A little flag on top.
    fill_convex(&[vec2(cx - rad * 0.3, cy - rad * 0.3 - 2.0), vec2(cx - rad * 0.3 + 9.0, cy - rad * 0.3 - 6.0), vec2(cx - rad * 0.3, cy - rad * 0.3 - 10.0)], Color::from_hex(0xff8c2e));
}

fn billboard(r: &mut Rng, th: &Theme, font: &Font, x: f32, y: f32, w: f32, h: f32) {
    rrect(x + SHADOW_OFFSET.x * 1.4, y + SHADOW_OFFSET.y * 1.4, w, h, 2.0, alpha(BLACK, 0.35));
    rrect(x, y, w, h, 2.0, Color::from_hex(0x2b2b2e));
    let col = *r.pick(&th.sign_colors);
    let col = if col.r + col.g + col.b < 0.5 { Color::from_hex(0xf2c230) } else { col };
    draw_rectangle(x + 3.0, y + 3.0, w - 6.0, h - 6.0, col);
    draw_rectangle(x + 3.0, y + 3.0, w - 6.0, (h - 6.0) * 0.3, shade(col, 1.25));
    let text_col = if col.r + col.g + col.b > 1.8 { Color::from_hex(0x1b1b1b) } else { Color::from_hex(0xfff6e5) };
    let name = *r.pick(&th.shop_names);
    let dims = measure_text(name, Some(font), 12, 1.0);
    if dims.width < w - 12.0 {
        draw_text_ex(name, x + (w - dims.width) / 2.0, y + h * 0.62, TextParams { font: Some(font), font_size: 12, color: text_col, ..Default::default() });
    }
    fake_script(r, x + 8.0, y + h - 9.0, w - 16.0, 5.0, text_col, false);
    // Frame struts.
    for i in 0..3 {
        let sx = x + w * (0.2 + 0.3 * i as f32);
        draw_line(sx, y + h, sx + 4.0, y + h + 8.0, 2.0, Color::from_hex(0x2b2b2e));
    }
}

/// Strokes that read as a script without being any real one.
fn fake_script(r: &mut Rng, x: f32, y: f32, len: f32, size: f32, color: Color, vertical: bool) {
    let tf = |lx: f32, ly: f32| if vertical { (x + ly - size / 2.0, y + lx) } else { (x + lx, y + ly - size / 2.0) };
    let mut lx = 0.0;
    while lx + size < len {
        let word_end = lx + size * r.range_i(2, 5) as f32;
        let we = word_end.min(len);
        let (a, b) = tf(lx, 0.0);
        let (c, d) = tf(we, 0.0);
        draw_line(a, b, c, d, 1.2, color);
        let mut gx = lx;
        while gx + size <= we {
            let n = r.range_i(1, 2);
            for _ in 0..n {
                let sx = gx + r.range(1.0, size - 1.0);
                let (a, b) = tf(sx, 0.0);
                let (c, d) = tf(sx + r.gauss() * 1.5, size * r.range(0.5, 1.0));
                draw_line(a, b, c, d, 1.1, color);
            }
            if r.chance(0.5) {
                let (a, b) = tf(gx + 1.0, size * 0.55);
                let (c, d) = tf(gx + size - 1.0, size * r.range(0.4, 0.9));
                draw_line(a, b, c, d, 1.0, color);
            }
            gx += size;
        }
        lx = we + size * 0.8;
    }
}

fn garbage_heap(r: &mut Rng, cx: f32, cy: f32, th: &Theme, scale: f32) {
    let s = scale;
    let mut pts = Vec::new();
    let n = 9;
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let rad = (13.0 + r.gauss() * 4.0) * s;
        pts.push(vec2(cx + a.cos() * rad * 1.3, cy + a.sin() * rad * 0.8));
    }
    let shadow: Vec<Vec2> = pts.iter().map(|p| *p + SHADOW_OFFSET * 0.35).collect();
    fill_convex(&shadow, alpha(BLACK, 0.3));
    fill_convex(&pts, Color::from_hex(0x6b5f52));
    for _ in 0..r.range_i(6, 12) {
        let col = if r.chance(0.6) { *r.pick(&th.cloth) } else { Color::from_hex(0x2e2c2a) };
        let (gx, gy) = (cx + r.gauss() * 9.0 * s, cy + r.gauss() * 5.0 * s);
        draw_rectangle_ex(gx, gy, r.range(3.0, 6.0) * s, r.range(2.0, 4.0) * s, DrawRectangleParams { rotation: r.range(0.0, 3.1), color: col, ..Default::default() });
    }
    draw_ellipse(cx + r.gauss() * 6.0, cy + r.gauss() * 3.0, 6.0 * s, 4.0 * s, r.range(0.0, 3.0), Color::from_hex(0x1f1f22));
}

fn tree(r: &mut Rng, x: f32, y: f32, rad: f32, th: &Theme) {
    draw_ellipse(x + SHADOW_OFFSET.x * 1.8, y + SHADOW_OFFSET.y * 1.8, rad * 1.05, rad * 0.95, 0.0, alpha(BLACK, 0.33));
    draw_circle(x, y, rad, shade(th.foliage, 0.8));
    for _ in 0..r.range_i(4, 7) {
        let a = r.range(0.0, std::f32::consts::TAU);
        let d = r.range(0.0, rad * 0.55);
        draw_circle(x + a.cos() * d, y + a.sin() * d, rad * r.range(0.35, 0.55), th.foliage);
    }
    for _ in 0..r.range_i(3, 6) {
        let a = r.range(2.8, 5.2); // upper-left quadrant, toward the sun
        let d = r.range(rad * 0.15, rad * 0.55);
        draw_circle(x + a.cos() * d, y + a.sin() * d, rad * r.range(0.22, 0.38), th.foliage_light);
    }
}

fn draw_stall(r: &mut Rng, kind: Stall, cx: f32, cy: f32, th: &Theme) {
    match kind {
        Stall::Fruit => {
            draw_ellipse(cx + 3.0, cy + 4.0, 15.0, 9.0, 0.0, alpha(BLACK, 0.3));
            draw_ellipse(cx, cy, 15.0, 9.0, 0.0, Color::from_hex(0x4a3b2a));
            let cols = [0xff8c2e, 0xf2c230, 0x4caf50, 0xe24b3b, 0x8d5bd9, 0xffd37a];
            for _ in 0..r.range_i(10, 16) {
                let col = Color::from_hex(*r.pick(&cols));
                let (px, py) = (cx + r.gauss() * 10.0, cy + r.gauss() * 5.0);
                draw_circle(px, py, 2.7, col);
                draw_circle(px - 0.8, py - 0.8, 1.0, alpha(WHITE, 0.35));
            }
        }
        Stall::Fabric => {
            rrect(cx - 10.0 + 3.0, cy - 9.0 + 4.0, 20.0, 18.0, 1.0, alpha(BLACK, 0.3));
            rrect(cx - 10.0, cy - 9.0, 20.0, 18.0, 1.0, Color::from_hex(0x5a4330));
            for i in 0..r.range_i(5, 8) {
                let col = *r.pick(&th.cloth);
                draw_rectangle_ex(cx - 8.0 + r.gauss() * 2.0, cy - 8.0 + i as f32 * 2.6, 16.0, 2.4, DrawRectangleParams { rotation: r.gauss() * 0.1, color: col, ..Default::default() });
            }
        }
        Stall::Tyres => {
            for i in 0..r.range_i(2, 5) {
                let (px, py) = (cx + r.gauss() * 5.0, cy - 8.0 + i as f32 * 7.0);
                draw_circle(px + 2.0, py + 3.0, 6.0, alpha(BLACK, 0.3));
                draw_circle(px, py, 6.0, Color::from_hex(0x1c1c1e));
                draw_circle(px, py, 3.2, Color::from_hex(0x3a3a3e));
            }
        }
        Stall::Sacks => {
            for _ in 0..r.range_i(3, 5) {
                let (px, py) = (cx + r.gauss() * 7.0, cy + r.gauss() * 7.0);
                draw_ellipse(px + 2.0, py + 3.0, 7.0, 5.5, 0.3, alpha(BLACK, 0.3));
                draw_ellipse(px, py, 7.0, 5.5, 0.3, Color::from_hex(0x9a7a4e));
                draw_circle(px + 5.0, py - 2.0, 1.5, Color::from_hex(0x5a4330));
            }
        }
        Stall::Buckets => {
            for _ in 0..r.range_i(4, 7) {
                let (px, py) = (cx + r.gauss() * 9.0, cy + r.gauss() * 8.0);
                let col = *r.pick(&th.cloth);
                draw_circle(px + 2.0, py + 2.5, 4.0, alpha(BLACK, 0.3));
                draw_circle(px, py, 4.0, col);
                draw_circle(px, py, 2.6, shade(col, 1.25));
            }
        }
        Stall::Chai => {
            rrect(cx - 13.0 + 3.0, cy - 8.0 + 4.0, 26.0, 16.0, 2.0, alpha(BLACK, 0.3));
            rrect(cx - 13.0, cy - 8.0, 26.0, 16.0, 2.0, Color::from_hex(0x6b4a2a));
            draw_circle(cx - 6.0, cy, 5.0, Color::from_hex(0xb8b8b8));
            draw_circle(cx - 6.0, cy, 2.0, Color::from_hex(0x333));
            for i in 0..4 {
                draw_circle(cx + 3.0 + (i % 2) as f32 * 5.0, cy - 4.0 + (i / 2) as f32 * 6.0, 1.8, Color::from_hex(0xf5f0e6));
            }
            draw_circle(cx + 18.0, cy + 10.0, 4.0, Color::from_hex(0xd94f3a));
        }
        Stall::Pho => {
            rrect(cx - 14.0 + 3.0, cy - 9.0 + 4.0, 28.0, 18.0, 2.0, alpha(BLACK, 0.3));
            rrect(cx - 14.0, cy - 9.0, 28.0, 18.0, 2.0, Color::from_hex(0x8a8f98));
            draw_circle(cx - 6.0, cy, 6.0, Color::from_hex(0x3a3a40));
            draw_circle(cx - 6.0, cy, 4.5, Color::from_hex(0xd8d2c0));
            draw_circle(cx + 6.0, cy, 5.0, Color::from_hex(0x3a3a40));
            draw_circle(cx + 6.0, cy, 3.6, Color::from_hex(0xc8a070));
            for i in 0..4 {
                let (sx, sy) = (cx - 10.0 + i as f32 * 7.0, cy + 15.0);
                draw_circle(sx, sy, 3.0, *r.pick(&[Color::from_hex(0xd9302b), Color::from_hex(0x1e4ea3), Color::from_hex(0x3fa0a0)]));
            }
            draw_circle(cx + 16.0, cy - 4.0, 4.0, Color::from_hex(0xf2c230));
        }
        Stall::Tandoor => {
            draw_circle(cx + 3.0, cy + 4.0, 8.5, alpha(BLACK, 0.3));
            draw_circle(cx, cy, 8.5, Color::from_hex(0x8a6a4a));
            draw_circle(cx, cy, 5.0, Color::from_hex(0x2a1a10));
            draw_circle(cx, cy, 2.5, Color::from_hex(0xff6a1a));
            for i in 0..6 {
                let a = i as f32 / 6.0 * std::f32::consts::TAU;
                draw_circle(cx + a.cos() * 11.0, cy + a.sin() * 11.0, 2.0, Color::from_hex(0xa0522d));
            }
        }
    }
}

/// Scattered remains of something the car drove through.
fn debris_pile(r: &mut Rng, x: f32, y: f32, th: &Theme, scale: f32) {
    for _ in 0..r.range_i(8, 14) {
        let col = if r.chance(0.5) { Color::from_hex(0x8a6a3c) } else { *r.pick(&th.cloth) };
        draw_rectangle_ex(
            x + r.gauss() * 18.0 * scale,
            y + r.gauss() * 16.0 * scale,
            r.range(3.0, 9.0) * scale,
            r.range(1.5, 3.0) * scale,
            DrawRectangleParams { rotation: r.range(0.0, 3.1), color: col, ..Default::default() },
        );
    }
    for _ in 0..4 {
        draw_circle(x + r.gauss() * 14.0, y + r.gauss() * 12.0, r.range(1.5, 3.0), Color::from_hex(0x2e2c2a));
    }
}

fn draw_kerb_item(k: &Kerb, th: &Theme, ty: &dyn Fn(f32) -> f32) {
    let mut r = Rng::new(k.seed);
    let x = kerb_x(k.side);
    let y = ty(k.wy);
    if k.wrecked {
        debris_pile(&mut r, x, y, th, 1.0);
        return;
    }
    match k.kind {
        KerbItem::Tree => {
            draw_rectangle(x - 9.0, y - 9.0, 18.0, 18.0, shade(th.ground, 0.75));
            let rad = r.range(20.0, 30.0);
            tree(&mut r, x, y, rad, th);
        }
        KerbItem::Scooters => {
            let n = r.range_i(2, 4);
            for i in 0..n {
                let sy = y - 14.0 + i as f32 * 16.0;
                let rot = outward(k.side) * -0.45 + r.gauss() * 0.1;
                let col = shade(*r.pick(&th.cloth), 0.85);
                draw_rectangle_ex(x + 2.0, sy + 3.0, 9.0, 20.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: alpha(BLACK, 0.3) });
                draw_rectangle_ex(x, sy, 9.0, 20.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: col });
                draw_rectangle_ex(x, sy, 6.0, 8.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: Color::from_hex(0x222) });
                draw_rectangle_ex(x - rot.sin() * 9.0, sy + rot.cos() * 9.0, 4.0, 4.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: Color::from_hex(0x111) });
            }
        }
        KerbItem::Rickshaw => {
            rrect(x - 6.0 + 3.0, y - 13.0 + 4.0, 12.0, 26.0, 2.0, alpha(BLACK, 0.3));
            rrect(x - 6.0, y - 13.0, 12.0, 26.0, 2.0, Color::from_hex(0x2a2a2e));
            let hood = if r.chance(0.5) { Color::from_hex(0x1c1c1e) } else { Color::from_hex(0xb02a2a) };
            rrect(x - 7.0, y - 13.0, 14.0, 13.0, 3.0, hood);
            draw_line(x - 7.0, y - 7.0, x + 7.0, y - 7.0, 1.0, alpha(WHITE, 0.2));
            for (wx, wy) in [(x - 8.0, y + 4.0), (x + 8.0, y + 4.0), (x, y + 15.0)] {
                draw_circle(wx, wy, 3.0, Color::from_hex(0x111));
            }
        }
        KerbItem::Garbage => {
            let gx = x + r.gauss() * 4.0;
            garbage_heap(&mut r, gx, y, th, 1.0);
        }
        KerbItem::Dog => {
            let coat = *r.pick(&[Color::from_hex(0xc9a46a), Color::from_hex(0x3a3330), Color::from_hex(0xe8e2d6)]);
            draw_ellipse(x + 2.0, y + 3.0, 8.0, 6.0, 0.4, alpha(BLACK, 0.3));
            draw_ellipse(x, y, 8.0, 6.0, 0.4, coat);
            draw_circle(x + 5.0, y - 3.0, 3.0, coat);
        }
        KerbItem::Cart => {
            rrect(x - 7.0 + 3.0, y - 12.0 + 4.0, 14.0, 24.0, 1.0, alpha(BLACK, 0.3));
            rrect(x - 7.0, y - 12.0, 14.0, 24.0, 1.0, Color::from_hex(0x9a6a3c));
            draw_rectangle_lines(x - 7.0, y - 12.0, 14.0, 24.0, 1.5, Color::from_hex(0x6a4428));
            for _ in 0..8 {
                draw_circle(x + r.gauss() * 4.0, y + r.gauss() * 8.0, 2.2, Color::from_hex(*r.pick(&[0xff8c2e, 0x4caf50, 0xf2c230])));
            }
            draw_rectangle(x - 10.0, y - 2.0, 3.0, 8.0, Color::from_hex(0x111));
            draw_rectangle(x + 7.0, y - 2.0, 3.0, 8.0, Color::from_hex(0x111));
            draw_line(x - 4.0, y + 12.0, x - 4.0, y + 20.0, 1.5, Color::from_hex(0x6a4428));
            draw_line(x + 4.0, y + 12.0, x + 4.0, y + 20.0, 1.5, Color::from_hex(0x6a4428));
        }
        KerbItem::Bollards => {
            for i in 0..3 {
                let by = y - 14.0 + i as f32 * 14.0;
                draw_circle(x + 2.5, by + 3.5, 3.0, alpha(BLACK, 0.3));
                draw_circle(x, by, 3.0, Color::from_hex(0xb8b0a4));
                draw_circle(x - 0.8, by - 0.8, 1.2, alpha(WHITE, 0.4));
            }
        }
        KerbItem::Puddle => {
            soft_ellipse(x + r.gauss() * 4.0, y, r.range(10.0, 18.0), r.range(5.0, 9.0), Color::new(0.3, 0.34, 0.4, 0.55), 2);
            draw_ellipse(x - 3.0, y - 2.0, 4.0, 1.5, 0.0, alpha(Color::from_hex(0xcfe3ff), 0.35));
        }
        KerbItem::Bench => {
            rrect(x - 4.0 + 3.0, y - 11.0 + 4.0, 8.0, 22.0, 1.0, alpha(BLACK, 0.3));
            rrect(x - 4.0, y - 11.0, 8.0, 22.0, 1.0, Color::from_hex(0x7a5a3a));
            draw_line(x, y - 11.0, x, y + 11.0, 1.0, Color::from_hex(0x5a3a22));
        }
        KerbItem::Acacia => {
            // Flat, wide, lacy canopy with a long shadow.
            let rad = r.range(26.0, 38.0);
            draw_ellipse(x + SHADOW_OFFSET.x * 2.2, y + SHADOW_OFFSET.y * 2.2, rad * 1.1, rad * 0.75, 0.0, alpha(BLACK, 0.3));
            draw_circle(x, y, 3.0, Color::from_hex(0x4a3a2a));
            for _ in 0..r.range_i(14, 22) {
                let a = r.range(0.0, std::f32::consts::TAU);
                let d = r.range(0.0, rad);
                let rr = r.range(5.0, 10.0);
                draw_ellipse(x + a.cos() * d, y + a.sin() * d * 0.7, rr, rr * 0.7, 0.0, shade(th.foliage, r.range(0.75, 1.0)));
            }
            for _ in 0..r.range_i(6, 10) {
                let a = r.range(2.8, 5.2);
                let d = r.range(0.0, rad * 0.8);
                draw_ellipse(x + a.cos() * d, y + a.sin() * d * 0.7, 5.0, 3.5, 0.0, th.foliage_light);
            }
        }
        KerbItem::Drums => {
            for i in 0..r.range_i(2, 4) {
                let (dx, dy) = (x + (i % 2) as f32 * 14.0 - 7.0, y - 8.0 + (i / 2) as f32 * 15.0);
                let col = *r.pick(&[Color::from_hex(0x3a6fb0), Color::from_hex(0xa65f3a), Color::from_hex(0x6f6f72), Color::from_hex(0xd9a93a)]);
                draw_circle(dx + 3.0, dy + 4.0, 7.0, alpha(BLACK, 0.35));
                draw_circle(dx, dy, 7.0, shade(col, 0.7));
                draw_circle(dx, dy, 5.5, col);
                draw_circle_lines(dx, dy, 3.0, 1.0, shade(col, 0.6));
                soft_ellipse(dx + 2.0, dy - 2.0, 3.0, 2.0, Color::new(0.5, 0.25, 0.1, 0.5), 1);
            }
        }
        KerbItem::TyreStack => {
            for i in 0..r.range_i(3, 6) {
                let (tx, tyy) = (x + r.gauss() * 6.0, y - 12.0 + i as f32 * 7.0);
                draw_circle(tx + 2.0, tyy + 3.0, 7.0, alpha(BLACK, 0.3));
                draw_circle(tx, tyy, 7.0, Color::from_hex(0x1c1c1e));
                draw_circle_lines(tx, tyy, 5.0, 1.0, Color::from_hex(0x333));
                draw_circle(tx, tyy, 3.0, Color::from_hex(0x3a3a3e));
            }
        }
        KerbItem::Goat => {
            goat(x + r.gauss() * 6.0, y, r.range(0.0, 6.28));
        }
        KerbItem::Rock => {
            let (rw, rh) = (r.range(8.0, 14.0), r.range(6.0, 10.0));
            draw_ellipse(x + 3.0, y + 4.0, rw, rh, 0.3, alpha(BLACK, 0.3));
            draw_ellipse(x, y, rw, rh, 0.3, Color::from_hex(0x8a8580));
            draw_ellipse(x - 2.0, y - 2.0, rw * 0.6, rh * 0.5, 0.3, Color::from_hex(0xaaa49c));
        }
        KerbItem::Termite => {
            draw_ellipse(x + 4.0, y + 6.0, 10.0, 7.0, 0.0, alpha(BLACK, 0.35));
            for i in 0..4 {
                let t = i as f32 / 4.0;
                draw_circle(x - t * 2.0, y - t * 3.0, 9.0 * (1.0 - t * 0.7), mix(Color::from_hex(0x8a5a38), Color::from_hex(0xc08a5a), t));
            }
        }
        KerbItem::Cattle => {
            // A grazing cow: body, head down, horns.
            let heading = r.range(0.0, 6.28);
            let (fy, fx) = heading.sin_cos();
            let coat = *r.pick(&[Color::from_hex(0x8a5a3a), Color::from_hex(0xe8e2d6), Color::from_hex(0x3a3330)]);
            draw_ellipse(x + 3.0, y + 4.0, 14.0, 8.0, heading, alpha(BLACK, 0.3));
            draw_ellipse(x, y, 13.0, 7.5, heading, coat);
            draw_circle(x + fx * 13.0, y + fy * 13.0, 4.5, shade(coat, 0.9));
            draw_line(x + fx * 14.0 - fy * 3.0, y + fy * 14.0 + fx * 3.0, x + fx * 16.0 - fy * 7.0, y + fy * 16.0 + fx * 7.0, 1.5, Color::from_hex(0xe8dcc0));
            draw_line(x + fx * 14.0 + fy * 3.0, y + fy * 14.0 - fx * 3.0, x + fx * 16.0 + fy * 7.0, y + fy * 16.0 - fx * 7.0, 1.5, Color::from_hex(0xe8dcc0));
        }
        KerbItem::BusShelter => {
            rrect(x - 10.0 + SHADOW_OFFSET.x, y - 18.0 + SHADOW_OFFSET.y, 20.0, 36.0, 2.0, alpha(BLACK, 0.35));
            rrect(x - 10.0, y - 18.0, 20.0, 36.0, 2.0, Color::from_hex(0x6a8fa8));
            draw_rectangle_lines(x - 10.0, y - 18.0, 20.0, 36.0, 1.5, Color::from_hex(0x3f5a6a));
            draw_line(x - 10.0, y, x + 10.0, y, 1.0, alpha(WHITE, 0.3));
            rrect(x - 12.0, y + 20.0, 24.0, 6.0, 1.0, Color::from_hex(0xf2c230));
        }
        KerbItem::Stools => {
            for i in 0..r.range_i(4, 7) {
                let (sx, sy) = (x + r.gauss() * 8.0, y - 14.0 + i as f32 * 5.5 + r.gauss() * 2.0);
                let col = *r.pick(&[Color::from_hex(0xd9302b), Color::from_hex(0x1e4ea3), Color::from_hex(0x3fa0a0), Color::from_hex(0xf2c230)]);
                draw_rectangle_ex(sx + 1.5, sy + 2.0, 5.0, 5.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: r.range(0.0, 1.5), color: alpha(BLACK, 0.3) });
                draw_rectangle_ex(sx, sy, 5.0, 5.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: r.range(0.0, 1.5), color: col });
            }
        }
        KerbItem::Kiosk => {
            let col = *r.pick(&th.awning);
            rrect(x - 12.0 + 4.0, y - 10.0 + 5.0, 24.0, 20.0, 2.0, alpha(BLACK, 0.35));
            rrect(x - 12.0, y - 10.0, 24.0, 20.0, 2.0, Color::from_hex(0x6a4a2e));
            rrect(x - 12.0, y - 10.0, 24.0, 7.0, 2.0, col);
            for i in 0..8 {
                let (gx, gy) = (x - 9.0 + (i % 4) as f32 * 6.0, y + (i / 4) as f32 * 5.0);
                draw_circle(gx, gy, 2.0, *r.pick(&th.cloth));
            }
            draw_rectangle(x - 13.0, y + 10.0, 26.0, 2.0, Color::from_hex(0x3a2a1a));
        }
        KerbItem::Hoop => {
            draw_circle(x + 3.0, y + 4.0, 4.0, alpha(BLACK, 0.3));
            rrect(x - 9.0, y - 4.0, 18.0, 4.0, 1.0, Color::from_hex(0xf5f0e6));
            draw_rectangle_lines(x - 9.0, y - 4.0, 18.0, 4.0, 1.0, Color::from_hex(0xd9302b));
            draw_circle_lines(x, y + 4.0, 4.5, 1.5, Color::from_hex(0xe06a2e));
            draw_circle(x, y - 2.0, 2.5, Color::from_hex(0x4a4a50));
        }
        KerbItem::Tricycle => {
            let rot = outward(k.side) * -0.3;
            draw_rectangle_ex(x + 2.0, y + 3.0, 8.0, 26.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: alpha(BLACK, 0.3) });
            draw_rectangle_ex(x, y, 8.0, 26.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: Color::from_hex(0x2c2c30) });
            let col = *r.pick(&[Color::from_hex(0xd9302b), Color::from_hex(0x1e4ea3), Color::from_hex(0xf2c230), Color::from_hex(0x3fa0a0)]);
            draw_rectangle_ex(x + outward(k.side) * 11.0, y + 2.0, 12.0, 18.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: shade(col, 0.7) });
            draw_rectangle_ex(x + outward(k.side) * 11.0, y + 2.0, 9.0, 14.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: col });
        }
        KerbItem::Fern => {
            for _ in 0..r.range_i(6, 10) {
                let a = r.range(0.0, std::f32::consts::TAU);
                let len = r.range(10.0, 18.0);
                let (ex, ey) = (x + a.cos() * len, y + a.sin() * len * 0.6);
                draw_line(x, y, ex, ey, 2.5, shade(th.foliage_light, r.range(0.7, 1.0)));
                for k in 1..4 {
                    let t = k as f32 / 4.0;
                    let (px, py) = (x + (ex - x) * t, y + (ey - y) * t);
                    draw_line(px, py, px - (ey - y) * 0.25, py + (ex - x) * 0.25, 1.2, th.foliage_light);
                    draw_line(px, py, px + (ey - y) * 0.25, py - (ex - x) * 0.25, 1.2, th.foliage_light);
                }
            }
        }
        KerbItem::Log => {
            let rot = r.range(-0.4, 0.4);
            draw_rectangle_ex(x + 3.0, y + 4.0, 44.0, 12.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: alpha(BLACK, 0.35) });
            draw_rectangle_ex(x, y, 44.0, 12.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: Color::from_hex(0x5a3e24) });
            draw_rectangle_ex(x, y - 2.0, 40.0, 3.0, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: Color::from_hex(0x7a5a38) });
            draw_circle(x + rot.cos() * 22.0, y + rot.sin() * 22.0, 6.0, Color::from_hex(0xc9a86a));
            draw_circle_lines(x + rot.cos() * 22.0, y + rot.sin() * 22.0, 3.5, 1.0, Color::from_hex(0x8a6a3c));
            soft_ellipse(x - 10.0, y + 2.0, 8.0, 4.0, Color::new(0.3, 0.6, 0.3, 0.5), 2);
        }
        KerbItem::Pine => {
            draw_rectangle(x - 9.0, y - 9.0, 18.0, 18.0, shade(th.ground, 0.92));
            let rad = r.range(14.0, 22.0);
            pine(&mut r, x, y, rad, th);
        }
        KerbItem::Snowbank => {
            // A plough's leavings: a grubby heap with a clean crest.
            let rot = r.range(-0.3, 0.3);
            draw_ellipse(x + 3.0, y + 4.0, 17.0, 10.0, rot, alpha(BLACK, 0.2));
            draw_ellipse(x, y, 17.0, 10.0, rot, Color::from_hex(0xdfe6ea));
            draw_ellipse(x + 5.0, y + 3.0, 9.0, 4.0, rot, alpha(Color::from_hex(0x9aa6ae), 0.55));
            draw_ellipse(x - 4.0, y - 3.0, 9.0, 5.0, rot, WHITE);
            for _ in 0..5 {
                draw_circle(x + r.gauss() * 7.0, y + r.gauss() * 4.0, 1.0, Color::from_hex(0x6e6b6a));
            }
        }
        KerbItem::Signpost => {
            draw_circle(x + 2.0, y + 3.0, 3.0, alpha(BLACK, 0.3));
            draw_circle(x, y, 3.0, Color::from_hex(0x5a4028));
            let n = r.range_i(2, 3);
            for i in 0..n {
                let dir = if (i + k.side as i32) % 2 == 0 { 1.0 } else { -1.0 };
                let yy = y - 8.0 + i as f32 * 7.0;
                draw_rectangle(if dir > 0.0 { x } else { x - 22.0 }, yy - 2.5, 22.0, 5.0, Color::from_hex(0xf2c230));
                let tip = x + dir * 22.0;
                fill_convex(&[vec2(tip, yy - 2.5), vec2(tip + dir * 4.0, yy), vec2(tip, yy + 2.5)], Color::from_hex(0xf2c230));
                draw_line(x + dir * 4.0, yy, x + dir * 16.0, yy, 1.0, alpha(BLACK, 0.6));
            }
        }
        KerbItem::FlowerCart => {
            rrect(x - 7.0 + 3.0, y - 12.0 + 4.0, 14.0, 24.0, 1.0, alpha(BLACK, 0.3));
            rrect(x - 7.0, y - 12.0, 14.0, 24.0, 1.0, Color::from_hex(0x7a5a3a));
            for _ in 0..14 {
                let col = *r.pick(&[Color::from_hex(0xff6a8a), Color::from_hex(0xf2c230), Color::from_hex(0xffffff), Color::from_hex(0xd94fa0), Color::from_hex(0xff8c2e)]);
                draw_circle(x + r.gauss() * 4.5, y + r.gauss() * 8.0, 2.4, col);
            }
            draw_rectangle(x - 10.0, y - 2.0, 3.0, 8.0, Color::from_hex(0x111));
            draw_rectangle(x + 7.0, y - 2.0, 3.0, 8.0, Color::from_hex(0x111));
        }
    }
}

/// Which side of the road the mountain rises on at world y; the other side
/// falls away to the valley. It swaps every ten chunks, as the road switchbacks.
pub fn uphill_side(wy: f32) -> usize {
    ((wy / (CHUNK_H * 10.0)).floor() as i64).rem_euclid(2) as usize
}

/// Mountainside under snow. The uphill plot is a rock cutting at the road
/// then terraces and ridge folds climbing away; the valley plot is a
/// guardrail, a drop, then forest. Light comes from the upper left, so a
/// slope that faces right sits in blue shadow and one that faces left is lit.
#[allow(clippy::too_many_arguments)]
fn alpine_plot(r: &mut Rng, th: &Theme, x0: f32, y: f32, x1: f32, h: f32, side: usize, wy: f32) {
    let w = x1 - x0;
    let out = outward(side);
    let front = frontage_x(side);
    let is_up = uphill_side(wy) == side;
    let shadowed = (side == 0) == is_up;
    let snow = th.ground;
    let shade_col = Color::from_hex(0x9fb4c8);
    draw_rectangle(x0, y, w, h, snow);
    // Overall slope shading: the uphill face steepens away from the road,
    // the valley face is steepest right at the edge.
    let far = (w - 20.0).max(10.0);
    if is_up {
        let (gx, c0, c1) = if side == 0 { (x0, alpha(shade_col, if shadowed { 0.5 } else { 0.12 }), alpha(shade_col, 0.0)) } else { (front + 20.0, alpha(shade_col, 0.0), alpha(shade_col, if shadowed { 0.5 } else { 0.12 })) };
        gradient_h(gx, y, far, h, c0, c1);
    } else {
        let a = if shadowed { 0.45 } else { 0.15 };
        if side == 0 {
            gradient_h(front - 90.0, y, 90.0, h, alpha(shade_col, 0.0), alpha(shade_col, a));
        } else {
            gradient_h(front, y, 90.0, h, alpha(shade_col, a), alpha(shade_col, 0.0));
        }
    }
    // Drifts in blue shadow, wind-polished crests in white, sparkle.
    for _ in 0..r.range_i(4, 9) {
        soft_ellipse(r.range(x0 + 10.0, x1 - 10.0), r.range(y + 6.0, y + h - 6.0), r.range(20.0, 60.0), r.range(8.0, 22.0), alpha(shade_col, 0.3), 2);
    }
    for _ in 0..r.range_i(3, 7) {
        soft_ellipse(r.range(x0 + 10.0, x1 - 10.0), r.range(y + 6.0, y + h - 6.0), r.range(14.0, 40.0), r.range(6.0, 14.0), alpha(WHITE, 0.7), 2);
    }
    for _ in 0..((w * h) / 3000.0) as i32 {
        draw_circle(r.range(x0, x1), r.range(y, y + h), 1.0, alpha(WHITE, 0.9));
    }

    // Ridge folds: a crest line wandering roughly along the road, lit on its
    // upper-left side, shadowed on the lower-right, rock breaking the crest.
    let folds = if is_up { r.range_i(3, 5) } else { r.range_i(1, 3) };
    for k in 0..folds {
        let d = if is_up { 60.0 + k as f32 * r.range(50.0, 80.0) } else { 110.0 + k as f32 * r.range(70.0, 110.0) };
        let lean = r.range(-0.45, 0.45);
        let wob = r.range(0.0, 6.28);
        let amp = r.range(8.0, 22.0);
        let mut pts: Vec<Vec2> = Vec::new();
        let mut yy = y - 10.0;
        while yy <= y + h + 10.0 {
            let t = (yy - y) / h;
            let x = front + out * (d + (t - 0.5) * lean * h + (t * 9.0 + wob).sin() * amp);
            pts.push(vec2(x, yy));
            yy += 12.0;
        }
        let inside = |x: f32| x > x0 - 30.0 && x < x1 + 30.0;
        for pair in pts.windows(2) {
            let (p, q) = (pair[0], pair[1]);
            if !inside(p.x) {
                continue;
            }
            // Shadow face spreads to the lower right, then the lit crest.
            for i in 0..7 {
                let o = 4.0 + i as f32 * 7.0;
                draw_line(p.x + o, p.y + o * 0.6, q.x + o, q.y + o * 0.6, 7.5, alpha(shade_col, 0.5 - i as f32 * 0.065));
            }
            draw_line(p.x - 4.0, p.y - 3.0, q.x - 4.0, q.y - 3.0, 6.0, alpha(WHITE, 1.0));
            draw_line(p.x, p.y, q.x, q.y, 1.5, alpha(shade(shade_col, 0.8), 0.7));
        }
        // Rock showing through along the crest, snow caught on its lit side.
        let mut yy = y + r.range(0.0, 50.0);
        while yy < y + h {
            let t = (yy - y) / h;
            let x = front + out * (d + (t - 0.5) * lean * h + (t * 9.0 + wob).sin() * amp);
            if inside(x) && r.chance(0.7) {
                let c = vec2(x + r.gauss() * 4.0, yy);
                let (rx, ry) = (r.range(12.0, 32.0), r.range(7.0, 16.0));
                let pts = jagged(r, c, rx, ry, 9);
                // Scree fanning out below, then the shadow and the rock itself.
                for _ in 0..r.range_i(6, 14) {
                    draw_circle(c.x + r.range(-rx, rx) * 0.8 + 6.0, c.y + ry + r.range(2.0, 16.0), r.range(1.0, 2.4), alpha(Color::from_hex(0x6e6b6a), 0.8));
                }
                let sh: Vec<Vec2> = pts.iter().map(|p| *p + vec2(6.0, 8.0)).collect();
                fill_star(c + vec2(6.0, 8.0), &sh, alpha(shade(shade_col, 0.7), 0.7));
                fill_star(c, &pts, Color::from_hex(0x5e5b5a));
                let inner: Vec<Vec2> = pts.iter().map(|p| c + (*p - c) * 0.55 - vec2(2.0, 3.0)).collect();
                fill_star(c - vec2(2.0, 3.0), &inner, Color::from_hex(0x858281));
                draw_ellipse(c.x - rx * 0.25, c.y - ry * 0.5, rx * 0.5, ry * 0.3, 0.0, alpha(WHITE, 0.9));
            }
            yy += r.range(36.0, 70.0);
        }
    }

    if is_up {
        // The cutting: a rock wall right at the road, netted against rockfall,
        // with snow on every ledge and a cornice along its top.
        let depth = r.range(34.0, 64.0);
        let (cx0, cx1) = if side == 0 { (front - depth, front) } else { (front, front + depth) };
        let rock = Color::from_hex(0x5a5755);
        draw_rectangle(cx0, y, cx1 - cx0, h, rock);
        let mut yy = y;
        while yy < y + h {
            let band = r.range(5.0, 12.0);
            draw_rectangle(cx0, yy, cx1 - cx0, band.min(y + h - yy), shade(rock, r.range(0.75, 1.25)));
            yy += band;
        }
        for _ in 0..r.range_i(5, 10) {
            let fy = r.range(y, y + h);
            draw_line(cx0, fy, cx1, fy + r.gauss() * 6.0, 1.0, alpha(BLACK, 0.35));
        }
        for _ in 0..r.range_i(5, 10) {
            draw_ellipse(r.range(cx0 + 4.0, cx1 - 4.0), r.range(y + 4.0, y + h - 4.0), r.range(4.0, 10.0), r.range(2.0, 4.0), 0.0, alpha(WHITE, 0.85));
        }
        // Lit top edge away from the road, dark base at the road.
        let (lit_x, dark_x) = if side == 0 { (cx0, cx1 - 5.0) } else { (cx1 - 5.0, cx0) };
        draw_rectangle(lit_x, y, 5.0, h, alpha(WHITE, 0.8));
        draw_rectangle(dark_x, y, 5.0, h, alpha(BLACK, 0.35));
        let px = if side == 0 { cx1 - 4.0 } else { cx0 + 4.0 };
        let mut yy = y + 6.0;
        while yy < y + h {
            draw_circle(px, yy, 2.0, Color::from_hex(0x2a2a2a));
            yy += 22.0;
        }
        // A few hardy pines on the terraces.
        for _ in 0..r.range_i(1, 3) {
            let px = front + out * r.range(depth + 20.0, far.max(depth + 30.0));
            if px > x0 + 8.0 && px < x1 - 8.0 {
                let py = r.range(y + 4.0, y + h - 4.0);
                let rad = r.range(9.0, 15.0);
                pine(r, px, py, rad, th);
            }
        }
    } else {
        // Guardrail along the verge, the drop beyond it, forest in the valley.
        let gx = front + out * 5.0;
        let mut yy = y;
        while yy < y + h {
            draw_rectangle(gx - 2.0, yy, 4.0, 5.0, Color::from_hex(0x3a3a3e));
            yy += 24.0;
        }
        draw_line(gx + out * 2.0, y, gx + out * 2.0, y + h, 3.0, Color::from_hex(0xc4c8ce));
        draw_line(gx + out * 3.5, y, gx + out * 3.5, y + h, 1.0, alpha(BLACK, 0.4));
        let (ex0, ex1) = if side == 0 { (front - 22.0, front - 8.0) } else { (front + 8.0, front + 22.0) };
        gradient_h(ex0, y, ex1 - ex0, h, if side == 0 { alpha(BLACK, 0.0) } else { alpha(BLACK, 0.3) }, if side == 0 { alpha(BLACK, 0.3) } else { alpha(BLACK, 0.0) });
        // Pines, thick further down the slope, big ones first.
        let n = ((w * h) / 5500.0) as i32 + 3;
        for i in 0..n {
            let t = i as f32 / n as f32;
            let dist = r.range(30.0, far).max(30.0);
            let px = front + out * dist;
            if px < x0 + 8.0 || px > x1 - 8.0 {
                continue;
            }
            let py = r.range(y + 4.0, y + h - 4.0);
            let rad = r.range(12.0, 26.0) * (1.2 - t * 0.4) * (0.7 + (dist / far.max(1.0)) * 0.5);
            pine(r, px, py, rad, th);
        }
        // A frozen tarn now and then.
        if r.chance(0.18) && h > 90.0 && w > 200.0 {
            let (tx, ty) = (front + out * r.range(120.0, far - 40.0), r.range(y + 40.0, y + h - 40.0));
            if tx > x0 + 50.0 && tx < x1 - 50.0 {
                let (rx, ry) = (r.range(30.0, 60.0), r.range(18.0, 34.0));
                draw_ellipse(tx, ty, rx + 5.0, ry + 4.0, 0.2, alpha(WHITE, 0.9));
                draw_ellipse(tx, ty, rx, ry, 0.2, Color::from_hex(0xbfd6e6));
                draw_ellipse(tx - rx * 0.2, ty - ry * 0.2, rx * 0.5, ry * 0.35, 0.2, alpha(WHITE, 0.5));
            }
        }
    }
    // Ski tracks wandering across.
    if r.chance(0.35) && h > 30.0 {
        let mut px = x0;
        let mut py = y + r.range(10.0, h - 10.0);
        while px < x1 {
            let nx = px + 24.0;
            let ny = (py + r.gauss() * 5.0).clamp(y + 3.0, y + h - 3.0);
            draw_line(px, py - 2.0, nx, ny - 2.0, 1.2, alpha(shade_col, 0.7));
            draw_line(px, py + 2.0, nx, ny + 2.0, 1.2, alpha(shade_col, 0.7));
            px = nx;
            py = ny;
        }
    }
}

/// A conifer from above: a dark cone of boughs with snow on the tips.
fn pine(r: &mut Rng, x: f32, y: f32, rad: f32, th: &Theme) {
    draw_ellipse(x + SHADOW_OFFSET.x * 1.4, y + SHADOW_OFFSET.y * 1.4, rad * 1.05, rad * 0.9, 0.0, alpha(BLACK, 0.3));
    draw_circle(x, y, rad, shade(th.foliage, 0.7));
    for k in 0..6 {
        let a = k as f32 / 6.0 * std::f32::consts::TAU + r.gauss() * 0.2;
        draw_ellipse(x + a.cos() * rad * 0.55, y + a.sin() * rad * 0.55, rad * 0.5, rad * 0.26, a, shade(th.foliage, 0.85));
    }
    draw_circle(x - rad * 0.12, y - rad * 0.12, rad * 0.55, th.foliage);
    draw_circle(x - rad * 0.2, y - rad * 0.2, rad * 0.25, th.foliage_light);
    for k in 0..7 {
        let a = k as f32 / 7.0 * std::f32::consts::TAU;
        let d = rad * r.range(0.55, 0.85);
        let lit = (a - 3.9).cos() * 0.5 + 0.5;
        draw_circle(x + a.cos() * d, y + a.sin() * d, rad * r.range(0.14, 0.24), alpha(WHITE, 0.45 + lit * 0.45));
    }
    draw_circle(x - rad * 0.2, y - rad * 0.2, rad * 0.1, alpha(WHITE, 0.9));
}

/// Rainforest: ground litter, then a canopy of overlapping crowns so dense
/// the ground barely shows, with light shafts and ferns at the road edge.
fn jungle_plot(r: &mut Rng, th: &Theme, x0: f32, y: f32, x1: f32, h: f32, side: usize) {
    let w = x1 - x0;
    draw_rectangle(x0, y, w, h, shade(th.ground, 0.8));
    for _ in 0..((w * h) / 2500.0) as i32 {
        draw_circle(r.range(x0, x1), r.range(y, y + h), r.range(2.0, 5.0), shade(th.ground, r.range(0.9, 1.3)));
    }
    // Crowns, big ones first so small ones sit on top.
    let n = ((w * h) / 2200.0) as i32 + 6;
    for i in 0..n {
        let t = i as f32 / n as f32;
        let rad = r.range(14.0, 46.0) * (1.3 - t * 0.6);
        let (cx, cy) = (r.range(x0, x1), r.range(y - 10.0, y + h + 10.0));
        let base = mix(th.foliage, th.foliage_light, r.range(0.0, 0.5));
        draw_circle(cx + SHADOW_OFFSET.x * 0.9, cy + SHADOW_OFFSET.y * 0.9, rad, alpha(BLACK, 0.3));
        draw_circle(cx, cy, rad, shade(base, 0.75));
        for _ in 0..4 {
            let a = r.range(0.0, std::f32::consts::TAU);
            let d = r.range(0.0, rad * 0.5);
            draw_circle(cx + a.cos() * d, cy + a.sin() * d, rad * r.range(0.4, 0.6), base);
        }
        for _ in 0..3 {
            let a = r.range(2.8, 5.2);
            let d = r.range(rad * 0.1, rad * 0.5);
            draw_circle(cx + a.cos() * d, cy + a.sin() * d, rad * r.range(0.2, 0.35), shade(base, 1.3));
        }
    }
    // Light shafts.
    for _ in 0..r.range_i(1, 3) {
        let sx = r.range(x0, x1);
        let sy = r.range(y, y + h);
        quad([vec2(sx, sy), vec2(sx + 30.0, sy), vec2(sx + 70.0, sy + 90.0), vec2(sx + 20.0, sy + 90.0)], alpha(Color::from_hex(0xfff3c0), 0.12));
    }
    // Ferns along the road edge.
    let edge = frontage_x(side);
    for _ in 0..r.range_i(3, 7) {
        let fx = edge + outward(side) * r.range(4.0, 40.0);
        let fy = r.range(y + 6.0, y + h - 6.0);
        for _ in 0..6 {
            let a = r.range(0.0, std::f32::consts::TAU);
            let len = r.range(8.0, 14.0);
            draw_line(fx, fy, fx + a.cos() * len, fy + a.sin() * len * 0.6, 2.0, th.foliage_light);
        }
    }
}

/// Open savanna: dry grass, red earth, scrub, rocks, termite mounds, the
/// odd baobab, and something grazing.
fn bush_plot(r: &mut Rng, th: &Theme, x0: f32, y: f32, x1: f32, h: f32) {
    let w = x1 - x0;
    let grass = Color::from_hex(0xb8a35e);
    draw_rectangle(x0, y, w, h, mix(th.ground, grass, 0.55));
    for _ in 0..r.range_i(3, 7) {
        soft_ellipse(r.range(x0 + 10.0, x1 - 10.0), r.range(y + 6.0, y + h - 6.0), r.range(18.0, 50.0), r.range(10.0, 26.0), alpha(th.ground, 0.55), 2);
    }
    // Grass tufts.
    for _ in 0..((w * h) / 900.0) as i32 {
        let (gx, gy) = (r.range(x0 + 3.0, x1 - 3.0), r.range(y + 3.0, y + h - 3.0));
        let col = shade(grass, r.range(0.75, 1.1));
        for k in 0..3 {
            let a = -1.2 + k as f32 * 0.6 + r.gauss() * 0.2;
            draw_line(gx, gy, gx + a.sin() * 5.0, gy - a.cos().abs() * 5.0, 1.0, col);
        }
    }
    // Scrub and stones.
    for _ in 0..r.range_i(4, 10) {
        let (sx, sy) = (r.range(x0 + 8.0, x1 - 8.0), r.range(y + 8.0, y + h - 8.0));
        let rad = r.range(5.0, 12.0);
        draw_ellipse(sx + 3.0, sy + 3.0, rad, rad * 0.7, 0.0, alpha(BLACK, 0.25));
        draw_circle(sx, sy, rad, shade(th.foliage, r.range(0.7, 1.0)));
        draw_circle(sx - rad * 0.3, sy - rad * 0.3, rad * 0.45, th.foliage_light);
    }
    for _ in 0..r.range_i(4, 9) {
        draw_circle(r.range(x0 + 4.0, x1 - 4.0), r.range(y + 4.0, y + h - 4.0), r.range(1.0, 3.0), Color::from_hex(0x8a8580));
    }
    if r.chance(0.35) && h > 60.0 {
        let (mx, my) = (r.range(x0 + 20.0, x1 - 20.0), r.range(y + 16.0, y + h - 16.0));
        for i in 0..4 {
            let t = i as f32 / 4.0;
            draw_circle(mx - t * 2.0, my - t * 3.0, 9.0 * (1.0 - t * 0.7), mix(Color::from_hex(0x8a5a38), Color::from_hex(0xc08a5a), t));
        }
    }
    if r.chance(0.3) && h > 90.0 && w > 90.0 {
        // Baobab: fat trunk, sparse crown.
        let (bx, by) = (r.range(x0 + 40.0, x1 - 40.0), r.range(y + 30.0, y + h - 30.0));
        draw_ellipse(bx + SHADOW_OFFSET.x * 2.0, by + SHADOW_OFFSET.y * 2.0, 30.0, 22.0, 0.0, alpha(BLACK, 0.3));
        draw_circle(bx, by, 11.0, Color::from_hex(0x8a7a66));
        draw_circle(bx - 3.0, by - 3.0, 6.0, Color::from_hex(0xa8988a));
        for k in 0..7 {
            let a = k as f32 / 7.0 * std::f32::consts::TAU;
            let d = r.range(16.0, 28.0);
            draw_line(bx, by, bx + a.cos() * d, by + a.sin() * d * 0.8, 3.0, Color::from_hex(0x6a5a46));
            draw_circle(bx + a.cos() * d, by + a.sin() * d * 0.8, r.range(5.0, 9.0), shade(th.foliage, 1.1));
        }
    }
    if r.chance(0.3) && h > 60.0 {
        let (sx, sy) = (r.range(x0 + 20.0, x1 - 20.0), r.range(y + 14.0, y + h - 14.0));
        if r.chance(0.5) {
            goat(sx, sy, r.range(0.0, 6.28));
        } else {
            let k = Kerb { side: 0, kind: KerbItem::Cattle, wy: 0.0, seed: r.next_u64(), wrecked: false };
            let _ = k;
            let heading = r.range(0.0, 6.28);
            let (fy, fx) = heading.sin_cos();
            let coat = *r.pick(&[Color::from_hex(0x8a5a3a), Color::from_hex(0xe8e2d6)]);
            draw_ellipse(sx + 3.0, sy + 4.0, 14.0, 8.0, heading, alpha(BLACK, 0.3));
            draw_ellipse(sx, sy, 13.0, 7.5, heading, coat);
            draw_circle(sx + fx * 13.0, sy + fy * 13.0, 4.5, shade(coat, 0.9));
        }
    }
    // A worn footpath.
    let py = y + r.range(10.0, h - 10.0);
    draw_line(x0, py, x1, py + r.gauss() * 14.0, 4.0, alpha(shade(th.ground, 1.2), 0.8));
}

/// A goat seen from above: white body, dark head, little horns.
fn goat(x: f32, y: f32, heading: f32) {
    let (fy, fx) = heading.sin_cos();
    draw_ellipse(x + 3.0, y + 4.0, 9.0, 4.5, heading, alpha(BLACK, 0.3));
    draw_ellipse(x, y, 8.5, 4.2, heading, Color::from_hex(0xece6d8));
    draw_circle(x + fx * 8.5, y + fy * 8.5, 2.8, Color::from_hex(0x4a3a2a));
    draw_line(x + fx * 9.0 - fy * 1.5, y + fy * 9.0 + fx * 1.5, x + fx * 11.0 - fy * 3.0, y + fy * 11.0 + fx * 3.0, 1.2, Color::from_hex(0xd8cfbf));
    draw_line(x + fx * 9.0 + fy * 1.5, y + fy * 9.0 - fx * 1.5, x + fx * 11.0 + fy * 3.0, y + fy * 11.0 - fx * 3.0, 1.2, Color::from_hex(0xd8cfbf));
    draw_line(x - fx * 8.0, y - fy * 8.0, x - fx * 10.5, y - fy * 10.5, 1.5, Color::from_hex(0xece6d8));
}

fn draw_pole_shadows_and_poles(plan: &ChunkPlan, ty: &dyn Fn(f32) -> f32, wires: u32) {
    let sh = SHADOW_OFFSET * 2.8;
    let next = pole_ys(plan.index + 1)[0];
    for (i, &wy) in plan.poles.iter().enumerate() {
        let y = ty(wy);
        let nwy = if i + 1 < plan.poles.len() { plan.poles[i + 1] } else { next };
        // Wire shadows across the road and along it.
        for k in 0..wires {
            let off = k as f32 * 3.0;
            draw_line(pole_x(0) + sh.x, y + sh.y + off, pole_x(1) + sh.x, y + sh.y + off + 2.0, 1.3, alpha(BLACK, 0.16));
        }
        for side in 0..2 {
            let px = pole_x(side);
            draw_line(px + sh.x, y + sh.y, px + sh.x, ty(nwy) + sh.y, 1.3, alpha(BLACK, 0.14));
            // The pole's own long shadow, then the pole.
            draw_line(px, y, px + sh.x * 1.6, y + sh.y * 1.6, 3.0, alpha(BLACK, 0.3));
            draw_circle(px, y, 4.5, Color::from_hex(0x3f3b36));
            draw_circle(px - 1.3, y - 1.3, 1.8, Color::from_hex(0x7c766c));
        }
    }
}

// ---------------------------------------------------------------------------
// Overhead layer, drawn every frame above the car
// ---------------------------------------------------------------------------

pub fn draw_overhead(plan: &ChunkPlan, th: &Theme, font: &Font, time: f32, to_screen: &dyn Fn(Vec2) -> Vec2) {
    let wire = Color::from_hex(0x1c1a18);
    if th.alpine && plan.index.rem_euclid(6) == 3 {
        // A cable car crossing high over the road, cabins creeping along it.
        let wy = plan.index as f32 * CHUNK_H + 300.0;
        let l = to_screen(vec2(-XMARGIN, wy));
        let rr = to_screen(vec2(VW + XMARGIN, wy));
        let cable = Color::from_hex(0x2a2a2e);
        for off in [0.0, 5.0] {
            draw_line(l.x, l.y + off, rr.x, rr.y + off, 1.6, alpha(cable, 0.9));
        }
        let span = rr.x - l.x;
        for k in 0..2 {
            let t = (time * 0.04 + k as f32 * 0.5).rem_euclid(1.0);
            let t = if k == 0 { t } else { 1.0 - t };
            let cx = l.x + span * t;
            let cy = l.y + (rr.y - l.y) * t + k as f32 * 5.0;
            rrect(cx - 9.0 + 46.0, cy + 70.0, 18.0, 22.0, 4.0, alpha(BLACK, 0.16));
            draw_line(cx, cy, cx, cy + 10.0, 2.0, cable);
            rrect(cx - 9.0, cy + 10.0, 18.0, 22.0, 4.0, Color::from_hex(0xc8102e));
            draw_rectangle(cx - 6.0, cy + 14.0, 12.0, 7.0, Color::from_hex(0x9fd0e8));
            rrect_lines(cx - 9.0, cy + 10.0, 18.0, 22.0, 4.0, 1.0, alpha(BLACK, 0.4));
        }
    }
    let next = pole_ys(plan.index + 1)[0];
    for (i, &wy) in plan.poles.iter().enumerate() {
        let nwy = if i + 1 < plan.poles.len() { plan.poles[i + 1] } else { next };
        let l = to_screen(vec2(pole_x(0), wy));
        let rr = to_screen(vec2(pole_x(1), wy));
        for k in 0..th.wires {
            let off = k as f32 * 3.0 + if k >= 3 { (k as f32 * 1.7).sin() * 4.0 } else { 0.0 };
            // A slight sag drawn as two segments.
            let mid = vec2((l.x + rr.x) / 2.0, l.y + off + 4.0 + k as f32 * 1.5);
            draw_line(l.x, l.y + off, mid.x, mid.y, 1.4, alpha(wire, 0.9));
            draw_line(mid.x, mid.y, rr.x, rr.y + off + 2.0, 1.4, alpha(wire, 0.9));
        }
        for side in 0..2 {
            let a = to_screen(vec2(pole_x(side), wy));
            let b = to_screen(vec2(pole_x(side), nwy));
            draw_line(a.x, a.y, b.x, b.y, 1.4, alpha(wire, 0.85));
            draw_line(a.x + 3.0, a.y, b.x + 3.0, b.y, 1.0, alpha(wire, 0.6));
            // Tangle at the pole top.
            draw_circle_lines(a.x, a.y, 5.0, 1.2, alpha(wire, 0.8));
            draw_circle(a.x, a.y, 2.5, Color::from_hex(0x5a554c));
        }
    }
    for lot in &plan.lots {
        if let Some((kx, ky, col)) = lot.kite {
            let out = outward(lot.side);
            let sway = (time * 1.3 + kx * 0.01).sin();
            let bob = (time * 2.1 + ky * 0.01).sin();
            let kite_w = vec2(kx - out * (110.0 + sway * 25.0), ky + 90.0 + bob * 18.0);
            let a = to_screen(vec2(kx, ky));
            let k = to_screen(kite_w);
            draw_line(a.x, a.y, k.x, k.y, 1.0, alpha(WHITE, 0.55));
            // Shadow far below on the ground.
            fill_convex(&[vec2(k.x + 50.0, k.y + 60.0), vec2(k.x + 58.0, k.y + 68.0), vec2(k.x + 50.0, k.y + 82.0), vec2(k.x + 42.0, k.y + 68.0)], alpha(BLACK, 0.12));
            fill_convex(&[vec2(k.x, k.y - 9.0), vec2(k.x + 7.0, k.y), vec2(k.x, k.y + 13.0), vec2(k.x - 7.0, k.y)], col);
            draw_line(k.x, k.y - 9.0, k.x, k.y + 13.0, 1.0, alpha(BLACK, 0.35));
            draw_line(k.x - 7.0, k.y, k.x + 7.0, k.y, 1.0, alpha(BLACK, 0.35));
            // Tail.
            let mut tp = vec2(k.x, k.y + 13.0);
            for i in 0..5 {
                let np = tp + vec2(((time * 6.0 + i as f32) * 1.7).sin() * 4.0 - out * 2.0, 6.0);
                draw_line(tp.x, tp.y, np.x, np.y, 1.2, alpha(col, 0.9));
                tp = np;
            }
        }
    }
    if let Some((wy, seed)) = plan.bunting {
        let mut r = Rng::new(seed);
        let l = to_screen(vec2(pole_x(0), wy));
        let rr = to_screen(vec2(pole_x(1), wy));
        if th.bunting_style == BuntingStyle::Vines {
            // A bough across the road carrying the creepers.
            draw_line(l.x, l.y + 2.0, rr.x, rr.y + 2.0, 6.0, alpha(BLACK, 0.25));
            draw_line(l.x, l.y, rr.x, rr.y, 5.0, Color::from_hex(0x4a3a26));
        } else {
            draw_line(l.x, l.y, rr.x, rr.y, 1.2, alpha(wire, 0.8));
        }
        let n = if th.bunting_style == BuntingStyle::Lanterns { 13 } else { 22 };
        for i in 0..n {
            let t = (i as f32 + 0.5) / n as f32;
            let x = lerp(l.x, rr.x, t) + (time * 2.5 + i as f32).sin() * 1.5;
            let y = lerp(l.y, rr.y, t);
            let col = th.bunting[(i + r.range_i(0, 0) as usize) % th.bunting.len()];
            if th.bunting_style == BuntingStyle::Vines {
                // A creeper looping down from the canopy.
                let len = 14.0 + ((i * 7) % 5) as f32 * 6.0;
                let sway = (time * 1.2 + i as f32).sin() * 3.0;
                draw_line(x, y, x + sway, y + len, 2.2, shade(col, 0.8));
                draw_circle(x + sway, y + len, 3.5, col);
                draw_circle(x + sway * 0.5 - 3.0, y + len * 0.5, 2.5, shade(col, 1.2));
                continue;
            }
            if th.bunting_style == BuntingStyle::Lanterns {
                draw_line(x, y, x, y + 5.0, 1.0, alpha(BLACK, 0.6));
                draw_circle(x, y + 11.0, 6.5, shade(col, 0.7));
                draw_circle(x - 1.0, y + 10.0, 5.0, col);
                draw_rectangle(x - 3.0, y + 4.5, 6.0, 2.0, Color::from_hex(0xf2c230));
                draw_rectangle(x - 3.0, y + 16.5, 6.0, 2.0, Color::from_hex(0xf2c230));
                draw_line(x, y + 18.0, x + (time * 3.0 + i as f32).sin() * 1.5, y + 25.0, 1.2, Color::from_hex(0xf2c230));
            } else {
                fill_convex(&[vec2(x - 5.0, y), vec2(x + 5.0, y), vec2(x, y + 10.0)], col);
            }
        }
    }
    if let Some((wy, text_idx, col_idx)) = plan.banner {
        let c = to_screen(vec2(VW / 2.0, wy));
        let col = th.sign_colors[col_idx];
        let (bw, bh) = (ROAD_W + 48.0, 26.0);
        let l = to_screen(vec2(pole_x(0), wy));
        let rr = to_screen(vec2(pole_x(1), wy));
        draw_line(l.x, l.y, c.x - bw / 2.0, c.y, 1.2, alpha(wire, 0.8));
        draw_line(c.x + bw / 2.0, c.y, rr.x, rr.y, 1.2, alpha(wire, 0.8));
        let flutter = (time * 4.0).sin() * 1.5;
        rrect(c.x - bw / 2.0, c.y - bh / 2.0 + flutter, bw, bh, 3.0, shade(col, 0.6));
        rrect(c.x - bw / 2.0 + 2.0, c.y - bh / 2.0 + 2.0 + flutter, bw - 4.0, bh - 4.0, 2.0, col);
        let text = th.banner_texts[text_idx];
        let text_col = if col.r + col.g + col.b > 1.8 { Color::from_hex(0x1b1b1b) } else { Color::from_hex(0xfff6e5) };
        let dims = measure_text(text, Some(font), 15, 1.0);
        draw_text_ex(text, c.x - dims.width / 2.0, c.y + 5.0 + flutter, TextParams { font: Some(font), font_size: 15, color: text_col, ..Default::default() });
    }
}
