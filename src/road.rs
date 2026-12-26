//! The road and its verges, generated chunk by chunk from a seed and baked
//! into render-target textures so each frame is a handful of draw calls.

use crate::consts::*;
use crate::rng::Rng;
use crate::scenery::{self, ChunkPlan};
use crate::theme::{Pavement, RoadStyle, Theme};
use crate::util::*;
use macroquad::prelude::*;

struct Chunk {
    index: i64,
    rt: RenderTarget,
    plan: ChunkPlan,
}

pub struct Road {
    chunks: Vec<Chunk>,
    noise: Texture2D,
    font: Font,
    dirty: Vec<i64>,
}

const RING: usize = 6;
const NOISE: f32 = 256.0;

impl Road {
    pub fn new(font: Font) -> Self {
        Road { chunks: Vec::new(), noise: crate::sprites::noise_texture(256, 7, 0.22), font, dirty: Vec::new() }
    }

    /// Forget every baked chunk (the theme changed).
    pub fn reset(&mut self) {
        self.chunks.clear();
        self.dirty.clear();
    }

    pub fn chunk_range(y_lo: f32, y_hi: f32) -> (i64, i64) {
        ((y_lo / CHUNK_H).floor() as i64, (y_hi / CHUNK_H).floor() as i64)
    }

    /// Make sure every chunk in `lo..=hi` is baked. Must be called with no
    /// scene camera active, because baking switches cameras.
    pub fn ensure(&mut self, lo: i64, hi: i64, theme: &Theme) {
        // Re-bake chunks whose plan changed (something on the pavement got wrecked).
        let dirty = std::mem::take(&mut self.dirty);
        for idx in dirty {
            if let Some(slot) = self.chunks.iter().position(|c| c.index == idx) {
                let rt = self.chunks[slot].rt.clone();
                self.bake(slot, &rt, theme);
            }
        }
        for idx in lo..=hi {
            if self.chunks.iter().any(|c| c.index == idx) {
                continue;
            }
            let slot = if self.chunks.len() < RING {
                let rt = render_target((VW + 2.0 * XMARGIN) as u32, CHUNK_H as u32);
                rt.texture.set_filter(FilterMode::Nearest);
                self.chunks.push(Chunk { index: idx, rt, plan: scenery::plan(idx, theme) });
                self.chunks.len() - 1
            } else {
                let mid = (lo + hi) / 2;
                let (slot, _) = self
                    .chunks
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, c)| (c.index - mid).abs())
                    .unwrap();
                self.chunks[slot].index = idx;
                self.chunks[slot].plan = scenery::plan(idx, theme);
                slot
            };
            let rt = self.chunks[slot].rt.clone();
            self.bake(slot, &rt, theme);
        }
    }

    pub fn plan_of(&self, idx: i64) -> Option<&ChunkPlan> {
        self.chunks.iter().find(|c| c.index == idx).map(|c| &c.plan)
    }

    /// Features whose trigger line lies in `(prev_y, y]`: rails and bridge ends.
    pub fn crossed(&self, prev_y: f32, y: f32) -> Vec<(scenery::Feature, f32)> {
        let mut out = Vec::new();
        for c in &self.chunks {
            if let Some(f) = &c.plan.feature {
                let lines: Vec<f32> = match f.kind {
                    scenery::Feature::Rail => vec![f.wy],
                    scenery::Feature::River { w } => vec![f.wy - w / 2.0 - 30.0, f.wy + w / 2.0 + 30.0],
                    _ => vec![],
                };
                for l in lines {
                    if l > prev_y && l <= y {
                        out.push((f.kind, l));
                    }
                }
            }
        }
        out
    }

    /// Mutable plan access; the chunk is re-baked on the next `ensure`.
    pub fn plan_mut(&mut self, idx: i64) -> Option<&mut ChunkPlan> {
        if !self.dirty.contains(&idx) {
            self.dirty.push(idx);
        }
        self.chunks.iter_mut().find(|c| c.index == idx).map(|c| &mut c.plan)
    }

    /// Wires, bunting and banners strung above the road, for visible chunks.
    /// Moving water on any river in view, drawn over the baked chunks.
    pub fn draw_water(&self, lo: i64, hi: i64, theme: &Theme, time: f32, to_screen: &dyn Fn(Vec2) -> Vec2) {
        for c in &self.chunks {
            if c.index >= lo && c.index <= hi {
                scenery::draw_water(&c.plan, theme, time, to_screen);
            }
        }
    }

    pub fn draw_overhead(&self, lo: i64, hi: i64, theme: &Theme, time: f32, to_screen: &dyn Fn(Vec2) -> Vec2) {
        for c in &self.chunks {
            if c.index >= lo && c.index <= hi {
                scenery::draw_overhead(&c.plan, theme, &self.font, time, to_screen);
            }
        }
    }

    /// Draw visible chunks as thin horizontal strips, each sheared sideways by
    /// `shear(world_y)`, which is how the road curves.
    pub fn draw(&self, lo: i64, hi: i64, to_screen_y: impl Fn(f32) -> f32, shear: &dyn Fn(f32) -> f32) {
        let w = VW + 2.0 * XMARGIN;
        let strips = (CHUNK_H / STRIP_H) as i32;
        for c in &self.chunks {
            if c.index < lo || c.index > hi {
                continue;
            }
            let y0 = c.index as f32 * CHUNK_H;
            for i in 0..strips {
                let wy0 = y0 + i as f32 * STRIP_H;
                let top = to_screen_y(wy0 + STRIP_H);
                if top > VH || top + STRIP_H < 0.0 {
                    continue;
                }
                let sx = -XMARGIN + shear(wy0 + STRIP_H * 0.5);
                draw_texture_ex(
                    &c.rt.texture,
                    sx,
                    top,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(w, STRIP_H)),
                        source: Some(Rect::new(0.0, i as f32 * STRIP_H, w, STRIP_H)),
                        flip_y: RT_FLIP,
                        ..Default::default()
                    },
                );
            }
        }
    }

    fn bake(&self, slot: usize, rt: &RenderTarget, th: &Theme) {
        let index = self.chunks[slot].index;
        let plan = &self.chunks[slot].plan;
        let y0 = index as f32 * CHUNK_H;
        let y1 = y0 + CHUNK_H;
        // World-forward -> texture y (texture top is the far end of the chunk).
        let ty = |wy: f32| CHUNK_H - (wy - y0);
        let cam = Camera2D { render_target: Some(rt.clone()), ..Camera2D::from_display_rect(Rect::new(-XMARGIN, 0.0, VW + 2.0 * XMARGIN, CHUNK_H)) };
        set_camera(&cam);
        clear_background(th.ground);

        let pave_l = LEFT_LIMIT;
        let pave_r = ROAD_X + ROAD_W + GUTTER_W + KERB_W;
        let kerb_l = ROAD_X - GUTTER_W - KERB_W;
        let kerb_r = ROAD_X + ROAD_W + GUTTER_W;

        // --- base fills -------------------------------------------------
        draw_rectangle(pave_l, 0.0, PAVE_W, CHUNK_H, th.pavement);
        draw_rectangle(pave_r, 0.0, PAVE_W, CHUNK_H, th.pavement);
        draw_rectangle(kerb_l + KERB_W, 0.0, GUTTER_W, CHUNK_H, th.gutter);
        draw_rectangle(ROAD_X + ROAD_W, 0.0, GUTTER_W, CHUNK_H, th.gutter);
        draw_rectangle(ROAD_X, 0.0, ROAD_W, CHUNK_H, th.asphalt);

        let dirt = th.road_style == RoadStyle::Dirt;
        if dirt {
            // No kerb: the graded surface feathers out into the verge.
            draw_rectangle(kerb_l, 0.0, KERB_W + GUTTER_W, CHUNK_H, th.pavement);
            draw_rectangle(ROAD_X + ROAD_W, 0.0, GUTTER_W + KERB_W, CHUNK_H, th.pavement);
            gradient_h(ROAD_X - 20.0, 0.0, 40.0, CHUNK_H, th.pavement, alpha(th.pavement, 0.0));
            gradient_h(ROAD_X + ROAD_W - 20.0, 0.0, 40.0, CHUNK_H, alpha(th.pavement, 0.0), th.pavement);
            let mut dr = Rng::from_parts(index, 0xD2);
            // Twin wheel ruts in each lane, darker and slightly wavy.
            for lane in 0..LANES {
                let cx = ROAD_X + LANE_W * (lane as f32 + 0.5);
                for off in [-26.0, 26.0] {
                    let mut yy = 0.0;
                    let wob = dr.range(0.0, 6.28);
                    while yy < CHUNK_H {
                        let x = cx + off + ((yy + y0) * 0.01 + wob).sin() * 5.0;
                        draw_rectangle(x - 9.0, yy, 18.0, 12.0, alpha(shade(th.asphalt, 0.78), 0.55));
                        yy += 12.0;
                    }
                }
            }
            // Washboard corrugations.
            let mut yy = (y0 / 9.0).floor() * 9.0 - y0;
            while yy < CHUNK_H {
                draw_rectangle(ROAD_X, yy, ROAD_W, 2.0, alpha(BLACK, 0.06));
                yy += 9.0;
            }
            // Loose stones and dust drifts.
            for _ in 0..dr.range_i(40, 70) {
                draw_circle(dr.range(ROAD_X, ROAD_X + ROAD_W), dr.range(0.0, CHUNK_H), dr.range(0.8, 2.4), shade(th.asphalt, dr.range(0.6, 1.3)));
            }
            for _ in 0..dr.range_i(3, 6) {
                soft_ellipse(dr.range(ROAD_X + 20.0, ROAD_X + ROAD_W - 20.0), dr.range(0.0, CHUNK_H), dr.range(30.0, 70.0), dr.range(10.0, 24.0), alpha(th.dust, 0.35), 2);
            }
        }
        // Kerb stones, 40 px blocks aligned to world so they continue across chunks.
        let k0 = (y0 / 40.0).floor() as i64;
        let k1 = (y1 / 40.0).ceil() as i64;
        for k in k0..=k1 {
            if dirt {
                break;
            }
            let wy = k as f32 * 40.0;
            let col = if k % 2 == 0 { th.kerb_a } else { th.kerb_b };
            for kx in [kerb_l, kerb_r] {
                draw_rectangle(kx, ty(wy + 40.0), KERB_W, 40.0, col);
                draw_line(kx, ty(wy), kx + KERB_W, ty(wy), 1.0, shade(col, 0.8));
            }
        }
        if !dirt {
            // Kerb face shading: dark toward the road, bright lip on the pavement side.
            gradient_h(kerb_l + KERB_W - 5.0, 0.0, 5.0, CHUNK_H, alpha(BLACK, 0.0), alpha(BLACK, 0.45));
            gradient_h(kerb_r, 0.0, 5.0, CHUNK_H, alpha(BLACK, 0.45), alpha(BLACK, 0.0));
            draw_rectangle(kerb_l, 0.0, 1.5, CHUNK_H, alpha(WHITE, 0.25));
            draw_rectangle(kerb_r + KERB_W - 1.5, 0.0, 1.5, CHUNK_H, alpha(WHITE, 0.25));
        }

        // Tyre-wear tracks where wheels usually run.
        for lane in 0..LANES {
            if dirt {
                break;
            }
            let cx = ROAD_X + LANE_W * (lane as f32 + 0.5);
            for off in [-24.0, 24.0] {
                gradient_h(cx + off - 14.0, 0.0, 14.0, CHUNK_H, alpha(BLACK, 0.0), alpha(BLACK, 0.10));
                gradient_h(cx + off, 0.0, 14.0, CHUNK_H, alpha(BLACK, 0.10), alpha(BLACK, 0.0));
            }
        }

        // Resurfaced patches go under the grain so they read as tarmac, not stickers.
        let mut r = Rng::from_parts(index, 0xA5);
        let wear = th.wear;
        for _ in 0..r.range_i(0, (2.0 * wear) as i32) {
            let w = r.range(40.0, 120.0);
            let h = r.range(50.0, 170.0);
            let x = r.range(ROAD_X + 8.0, ROAD_X + ROAD_W - 8.0 - w);
            let y = r.range(0.0, CHUNK_H - h);
            let col = if r.chance(0.5) { th.asphalt_patch_light } else { th.asphalt_patch_dark };
            rrect(x - 2.5, y - 2.5, w + 5.0, h + 5.0, 6.0, shade(th.asphalt, 0.8));
            rrect(x, y, w, h, 5.0, mix(th.asphalt, col, 0.55));
        }

        // --- grain -------------------------------------------------------
        let n0 = (y0 / NOISE).floor() as i64;
        let n1 = (y1 / NOISE).ceil() as i64;
        for ny in n0..=n1 {
            let wy = ny as f32 * NOISE;
            let mut x = -XMARGIN;
            while x < VW + XMARGIN {
                draw_texture_ex(
                    &self.noise,
                    x,
                    ty(wy + NOISE),
                    WHITE,
                    DrawTextureParams { dest_size: Some(vec2(NOISE, NOISE)), ..Default::default() },
                );
                x += NOISE;
            }
        }

        // --- pavement surface -------------------------------------------
        if th.pavement_style == Pavement::Dirt {
            // Packed earth: tyre ruts, stones and a dusty centre line.
            let mut dr = Rng::from_parts(index, 0xD1);
            for px in [pave_l, pave_r] {
                for _ in 0..dr.range_i(20, 34) {
                    let (sx, sy) = (dr.range(px + 3.0, px + PAVE_W - 3.0), dr.range(0.0, CHUNK_H));
                    draw_circle(sx, sy, dr.range(1.0, 2.6), shade(th.pavement, dr.range(0.6, 0.85)));
                }
                for _ in 0..dr.range_i(3, 6) {
                    soft_ellipse(dr.range(px + 10.0, px + PAVE_W - 10.0), dr.range(0.0, CHUNK_H), dr.range(10.0, 26.0), dr.range(6.0, 14.0), alpha(shade(th.pavement, 0.8), 0.5), 2);
                }
                gradient_h(px + PAVE_W * 0.35, 0.0, PAVE_W * 0.3, CHUNK_H, alpha(shade(th.pavement, 1.15), 0.0), alpha(shade(th.pavement, 1.15), 0.35));
                gradient_h(px + PAVE_W * 0.65, 0.0, PAVE_W * 0.3, CHUNK_H, alpha(shade(th.pavement, 1.15), 0.35), alpha(shade(th.pavement, 1.15), 0.0));
            }
        }
        let s0 = (y0 / 60.0).floor() as i64;
        let s1 = (y1 / 60.0).ceil() as i64;
        for s in s0..=s1 {
            if th.pavement_style != Pavement::Slabs {
                break;
            }
            let wy = s as f32 * 60.0;
            for (px, side) in [(pave_l, 0u64), (pave_r, 1u64)] {
                let mut r = Rng::from_parts(s, 0x51AB + side);
                draw_line(px, ty(wy), px + PAVE_W, ty(wy), 1.5, th.pavement_line);
                if r.chance(0.3) {
                    let tint = if r.chance(0.5) { alpha(BLACK, 0.07) } else { alpha(WHITE, 0.07) };
                    draw_rectangle(px, ty(wy + 60.0), PAVE_W / 2.0, 60.0, tint);
                }
                if r.chance(0.15) {
                    // A cracked slab.
                    let sx = px + r.range(10.0, PAVE_W - 10.0);
                    let sy = ty(wy + r.range(5.0, 55.0));
                    crack(&mut r, sx, sy, 4, 8.0, th.pavement_line);
                }
            }
        }
        if th.pavement_style == Pavement::Slabs {
            draw_line(pave_l + PAVE_W / 2.0, 0.0, pave_l + PAVE_W / 2.0, CHUNK_H, 1.5, th.pavement_line);
            draw_line(pave_r + PAVE_W / 2.0, 0.0, pave_r + PAVE_W / 2.0, CHUNK_H, 1.5, th.pavement_line);
        }

        // --- asphalt wear ------------------------------------------------
        for _ in 0..r.range_i(0, (3.0 * wear) as i32) {
            let x = r.range(ROAD_X + 20.0, ROAD_X + ROAD_W - 20.0);
            let y = r.range(20.0, CHUNK_H - 20.0);
            let segs = r.range_i(5, 12) as usize;
            crack(&mut r, x, y, segs, 16.0, Color::from_hex(0x27262a));
        }
        for _ in 0..r.range_i(0, 3) {
            let x = r.range(ROAD_X + 30.0, ROAD_X + ROAD_W - 30.0);
            let y = r.range(30.0, CHUNK_H - 30.0);
            let k = r.range(0.6, 1.4);
            for _ in 0..4 {
                let dx = r.gauss() * 14.0;
                let dy = r.gauss() * 20.0;
                soft_ellipse(x + dx, y + dy, 12.0 * k, 18.0 * k, Color::new(0.08, 0.08, 0.1, 0.5), 3);
            }
        }
        for _ in 0..r.range_i(0, (2.0 * wear) as i32) {
            let x = r.range(ROAD_X + 30.0, ROAD_X + ROAD_W - 30.0);
            let y = r.range(30.0, CHUNK_H - 30.0);
            let rx = r.range(12.0, 26.0);
            let ry = rx * r.range(0.6, 1.1);
            // A broken, craggy hollow: jagged rim, stepped dark bottom, cracks.
            let c = vec2(x, y);
            let pts = jagged(&mut r, c, rx, ry, 18);
            let scaled = |k: f32, off: Vec2| -> Vec<Vec2> { pts.iter().map(|p| c + off + (*p - c) * k).collect() };
            for i in (1..pts.len()).step_by(4) {
                let mut p = pts[i];
                let mut d = (p - c).normalize_or_zero();
                for _ in 0..r.range_i(2, 4) {
                    let q = p + d * r.range(4.0, 9.0);
                    draw_line(p.x, p.y, q.x, q.y, 1.2, shade(th.asphalt, 0.45));
                    p = q;
                    d = (d + vec2(r.gauss() * 0.6, r.gauss() * 0.6)).normalize_or_zero();
                }
            }
            fill_star(c, &scaled(1.18, Vec2::ZERO), shade(th.asphalt, 1.25));
            if dirt {
                fill_star(c + vec2(2.0, 2.0), &scaled(1.0, vec2(2.0, 2.0)), shade(th.asphalt, 0.5));
                fill_star(c - vec2(1.0, 1.0), &scaled(0.66, vec2(-1.0, -1.0)), Color::new(0.35, 0.3, 0.25, 1.0));
                draw_ellipse(x - 3.0, y - 3.0, rx * 0.3, ry * 0.25, 0.3, alpha(Color::from_hex(0xcfe3ff), 0.3));
            } else {
                fill_star(c + vec2(2.0, 2.0), &scaled(1.0, vec2(2.0, 2.0)), Color::from_hex(0x1f1e22));
                fill_star(c - vec2(2.0, 2.0), &scaled(0.66, vec2(-2.0, -2.0)), Color::from_hex(0x2a2930));
            }
            for _ in 0..r.range_i(4, 9) {
                let a = r.range(0.0, std::f32::consts::TAU);
                let d = r.range(1.05, 1.45);
                draw_circle(x + a.cos() * rx * d, y + a.sin() * ry * d, r.range(1.2, 2.6), shade(th.asphalt, r.range(0.5, 1.3)));
            }
        }
        if !dirt && r.chance(0.3) {
            let x = r.range(ROAD_X + 60.0, ROAD_X + ROAD_W - 60.0);
            let y = r.range(40.0, CHUNK_H - 40.0);
            draw_circle(x, y, 23.0, Color::from_hex(0x5a585e));
            draw_circle(x, y, 20.0, Color::from_hex(0x46444a));
            for i in 0..5 {
                let yy = y - 12.0 + i as f32 * 6.0;
                draw_line(x - 14.0, yy, x + 14.0, yy, 1.5, Color::from_hex(0x5e5c62));
            }
            draw_circle_lines(x, y, 20.0, 1.5, Color::from_hex(0x2b2a2e));
        }
        for _ in 0..if dirt { 0 } else { r.range_i(0, 2) } {
            let left = r.chance(0.5);
            let x = if left { ROAD_X + 2.0 } else { ROAD_X + ROAD_W - 38.0 };
            let y = r.range(20.0, CHUNK_H - 40.0);
            rrect(x, y, 36.0, 20.0, 2.0, Color::from_hex(0x242428));
            for i in 0..4 {
                draw_rectangle(x + 4.0 + i as f32 * 8.0, y + 3.0, 4.0, 14.0, Color::from_hex(0x111114));
            }
        }

        // --- paint -------------------------------------------------------
        let e0 = (y0 / 40.0).floor() as i64;
        let e1 = (y1 / 40.0).ceil() as i64;
        for e in e0..=e1 {
            if dirt {
                break;
            }
            let wy = e as f32 * 40.0;
            for (side, ex) in [(0u64, ROAD_X + 12.0), (1u64, ROAD_X + ROAD_W - 17.0)] {
                let mut rr = Rng::from_parts(e, 0xE0 + side);
                if rr.chance(0.1) {
                    continue;
                }
                draw_rectangle(ex, ty(wy + 40.0), 5.0, 40.0, alpha(th.edge_paint, rr.range(0.45, 0.85)));
            }
        }
        let d0 = (y0 / 96.0).floor() as i64 - 1;
        let d1 = (y1 / 96.0).ceil() as i64;
        for d in d0..=d1 {
            if dirt {
                break;
            }
            let wy = d as f32 * 96.0;
            for lane in 1..LANES {
                let mut rr = Rng::from_parts(d, 0xD0 + lane as u64);
                if rr.chance(0.08) {
                    continue;
                }
                let x = ROAD_X + LANE_W * lane as f32 - 3.0;
                draw_rectangle(x, ty(wy + 48.0), 6.0, 48.0, alpha(th.lane_paint, rr.range(0.5, 0.9)));
            }
        }

        // --- changing surfaces (jungle): dirt and flood stretches over the tarmac
        if th.surfaces {
            let s0 = (y0 / crate::surface::SEG).floor() as i64;
            let s1 = (y1 / crate::surface::SEG).floor() as i64;
            let mut sr = Rng::from_parts(index, 0x5F);
            for k in s0..=s1 {
                let kind = crate::surface::segment(k);
                if kind == crate::surface::Surface::Tarmac {
                    continue;
                }
                let (wa, wb) = ((k as f32 * crate::surface::SEG).max(y0), ((k + 1) as f32 * crate::surface::SEG).min(y1));
                if wb <= wa {
                    continue;
                }
                let (top, h) = (ty(wb), wb - wa);
                match kind {
                    crate::surface::Surface::Dirt => {
                        let dirt = Color::from_hex(0x8a6a44);
                        draw_rectangle(ROAD_X - 6.0, top, ROAD_W + 12.0, h, dirt);
                        for lane in 0..LANES {
                            let cx = ROAD_X + LANE_W * (lane as f32 + 0.5);
                            for off in [-26.0, 26.0] {
                                draw_rectangle(cx + off - 9.0, top, 18.0, h, alpha(shade(dirt, 0.78), 0.55));
                            }
                        }
                        for _ in 0..(h / 10.0) as i32 {
                            draw_circle(sr.range(ROAD_X, ROAD_X + ROAD_W), sr.range(top, top + h), sr.range(0.8, 2.4), shade(dirt, sr.range(0.6, 1.3)));
                        }
                        for _ in 0..(h / 90.0) as i32 + 1 {
                            soft_ellipse(sr.range(ROAD_X + 30.0, ROAD_X + ROAD_W - 30.0), sr.range(top, top + h), sr.range(16.0, 30.0), sr.range(8.0, 14.0), Color::new(0.3, 0.22, 0.14, 0.6), 2);
                        }
                    }
                    crate::surface::Surface::Flood => {
                        let water = th.water;
                        draw_rectangle(ROAD_X - 30.0, top, ROAD_W + 60.0, h, alpha(water, 0.78));
                        gradient_h(ROAD_X - 50.0, top, 20.0, h, alpha(water, 0.0), alpha(water, 0.78));
                        gradient_h(ROAD_X + ROAD_W + 30.0, top, 20.0, h, alpha(water, 0.78), alpha(water, 0.0));
                        for _ in 0..(h / 18.0) as i32 {
                            let yy = sr.range(top, top + h);
                            let x = sr.range(ROAD_X - 20.0, ROAD_X + ROAD_W - 40.0);
                            draw_line(x, yy, x + sr.range(20.0, 70.0), yy + sr.gauss() * 1.5, 1.2, alpha(shade(water, 1.4), 0.5));
                        }
                        for _ in 0..(h / 60.0) as i32 + 1 {
                            draw_ellipse(sr.range(ROAD_X, ROAD_X + ROAD_W), sr.range(top, top + h), 4.0, 2.0, sr.range(0.0, 3.0), Color::from_hex(0x5fa045));
                        }
                    }
                    _ => {}
                }
                // Broken edge where the tarmac ends and begins.
                for yy in [top, top + h] {
                    if yy > 0.5 && yy < CHUNK_H - 0.5 {
                        let mut x = ROAD_X;
                        while x < ROAD_X + ROAD_W {
                            draw_rectangle(x, yy - 2.0 + sr.gauss() * 2.0, sr.range(6.0, 18.0), 3.0, Color::from_hex(0x2a2a2e));
                            x += sr.range(10.0, 24.0);
                        }
                    }
                }
            }
        }

        // --- dust blown in from the verges ---------------------------------
        gradient_h(ROAD_X, 0.0, 85.0, CHUNK_H, alpha(th.dust, 0.34), alpha(th.dust, 0.0));
        gradient_h(ROAD_X + ROAD_W - 85.0, 0.0, 85.0, CHUNK_H, alpha(th.dust, 0.0), alpha(th.dust, 0.34));
        gradient_h(pave_l + PAVE_W - 30.0, 0.0, 30.0, CHUNK_H, alpha(th.dust, 0.0), alpha(th.dust, 0.25));
        gradient_h(pave_r, 0.0, 30.0, CHUNK_H, alpha(th.dust, 0.25), alpha(th.dust, 0.0));

        // --- the city on both sides, and furniture on the pavements --------
        scenery::bake(plan, th, &self.font, &ty);
        scenery::draw_features(plan, th, &ty);

        // --- milestones, start and finish ----------------------------------
        let in_chunk = |wy: f32| wy > y0 - 120.0 && wy < y1 + 120.0;
        for km in 1..(LEVEL_LENGTH_M / 1000.0) as i32 {
            let wy = km as f32 * 1000.0 * PX_PER_M;
            if in_chunk(wy) {
                let remaining = (LEVEL_LENGTH_M / 1000.0) as i32 - km;
                self.sign(pave_r + PAVE_W - 44.0, ty(wy), th, &format!("{} km", remaining));
            }
        }
        if in_chunk(-80.0) {
            self.gate(ty(-80.0), th, "START");
        }
        let finish = LEVEL_LENGTH_M * PX_PER_M;
        if in_chunk(finish) {
            self.gate(ty(finish), th, &format!("FINISH  ·  {} CITY LIMITS", th.city));
        }

        set_default_camera();
    }

    fn sign(&self, x: f32, y: f32, th: &Theme, line2: &str) {
        let (w, h) = (84.0, 40.0);
        rrect(x - w / 2.0 + SHADOW_OFFSET.x * 0.6, y - h / 2.0 + SHADOW_OFFSET.y * 0.6, w, h, 4.0, alpha(BLACK, 0.3));
        draw_circle(x + 3.0, y + h / 2.0 + 10.0, 5.0, alpha(BLACK, 0.3));
        rrect(x - w / 2.0, y - h / 2.0, w, h, 4.0, Color::from_hex(0x2b2824));
        rrect(x - w / 2.0 + 3.0, y - h / 2.0 + 3.0, w - 6.0, h - 6.0, 3.0, th.sign_plate);
        self.text_center(th.city, x, y - 6.0, 13, th.sign_text);
        self.text_center(line2, x, y + 12.0, 18, th.sign_text);
        draw_circle(x, y + h / 2.0 + 6.0, 5.0, Color::from_hex(0x5c5852));
        draw_circle(x - 1.5, y + h / 2.0 + 4.5, 2.0, Color::from_hex(0x8a857c));
    }

    fn gate(&self, y: f32, th: &Theme, label: &str) {
        // Checkered band on the tarmac.
        let sq = 20.0;
        let cols = (ROAD_W / sq) as i32;
        for row in 0..2 {
            for c in 0..cols {
                let dark = (row + c) % 2 == 0;
                let col = if dark { Color::from_hex(0x1e1e22) } else { Color::from_hex(0xefeadc) };
                draw_rectangle(ROAD_X + c as f32 * sq, y - sq + row as f32 * sq, sq, sq, col);
            }
        }
        // Overhead banner between two posts.
        let bx0 = ROAD_X - 34.0;
        let bx1 = ROAD_X + ROAD_W + 34.0;
        let bh = 38.0;
        let by = y - 70.0;
        rrect(bx0 + SHADOW_OFFSET.x, by + SHADOW_OFFSET.y, bx1 - bx0, bh, 5.0, alpha(BLACK, 0.35));
        rrect(bx0, by, bx1 - bx0, bh, 5.0, shade(th.banner, 0.6));
        rrect(bx0 + 3.0, by + 3.0, bx1 - bx0 - 6.0, bh - 6.0, 4.0, th.banner);
        rrect_lines(bx0 + 7.0, by + 7.0, bx1 - bx0 - 14.0, bh - 14.0, 3.0, 1.5, alpha(WHITE, 0.35));
        self.text_center(label, (bx0 + bx1) / 2.0, by + bh / 2.0 + 7.0, 21, Color::from_hex(0xfff4df));
        for px in [bx0 + 8.0, bx1 - 8.0] {
            draw_circle(px + 4.0, by + bh / 2.0 + 5.0, 7.0, alpha(BLACK, 0.35));
            draw_circle(px, by + bh / 2.0, 7.0, Color::from_hex(0x3a3a40));
            draw_circle(px - 2.0, by + bh / 2.0 - 2.0, 3.0, Color::from_hex(0x7a7a82));
        }
    }

    fn text_center(&self, s: &str, x: f32, y: f32, size: u16, color: Color) {
        let dims = measure_text(s, Some(&self.font), size, 1.0);
        draw_text_ex(s, x - dims.width / 2.0, y, TextParams { font: Some(&self.font), font_size: size, color, ..Default::default() });
    }
}

/// Jagged polyline crack that wanders mostly along the road direction.
fn crack(r: &mut Rng, x: f32, y: f32, segments: usize, step: f32, color: Color) {
    let mut px = x;
    let mut py = y;
    let dir = if r.chance(0.5) { 1.0 } else { -1.0 };
    for _ in 0..segments {
        let nx = px + r.gauss() * step * 0.7;
        let ny = py + dir * step * r.range(0.4, 1.0);
        draw_line(px, py, nx, ny, 2.0, color);
        if r.chance(0.3) {
            let bx = nx + r.gauss() * step;
            let by = ny + r.gauss() * step * 0.5;
            draw_line(nx, ny, bx, by, 1.3, color);
        }
        px = nx;
        py = ny;
    }
}
