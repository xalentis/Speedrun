//! Heads-up display: progress bar, speedometer, damage, weapon slot, score.

use crate::consts::*;
use crate::theme::Theme;
use crate::util::*;
use macroquad::prelude::*;

pub struct WeaponView {
    pub name: &'static str,
    /// Remaining fuel or charges, 0..1.
    pub fraction: f32,
    pub detail: String,
    pub active: bool,
    /// Fired with Space (the shield runs by itself).
    pub manual: bool,
}

pub struct HudData<'a> {
    pub theme: &'a Theme,
    pub distance_m: f32,
    pub speed: f32,
    pub damage: f32,
    pub score: i64,
    pub elapsed: f32,
    pub weapon: Option<WeaponView>,
    pub nitro: f32,
}

pub struct Hud {
    pub font: Font,
    pub font_c: Font,
}

impl Hud {
    pub fn text(&self, s: &str, x: f32, y: f32, size: u16, color: Color) {
        draw_text_ex(s, x, y, TextParams { font: Some(&self.font), font_size: size, color, ..Default::default() });
    }
    pub fn text_c(&self, s: &str, x: f32, y: f32, size: u16, color: Color) {
        draw_text_ex(s, x, y, TextParams { font: Some(&self.font_c), font_size: size, color, ..Default::default() });
    }
    pub fn text_center(&self, s: &str, x: f32, y: f32, size: u16, color: Color) {
        let d = measure_text(s, Some(&self.font), size, 1.0);
        self.text(s, x - d.width / 2.0, y, size, color);
    }
    pub fn text_right(&self, s: &str, x: f32, y: f32, size: u16, color: Color) {
        let d = measure_text(s, Some(&self.font), size, 1.0);
        self.text(s, x - d.width, y, size, color);
    }
    pub fn text_c_center(&self, s: &str, x: f32, y: f32, size: u16, color: Color) {
        let d = measure_text(s, Some(&self.font_c), size, 1.0);
        self.text_c(s, x - d.width / 2.0, y, size, color);
    }

    pub fn draw(&self, d: &HudData) {
        let ink = Color::from_hex(0xfff6e5);
        let dim = alpha(ink, 0.65);
        let panel = Color::new(0.06, 0.06, 0.08, 0.62);
        let amber = Color::from_hex(0xf0a132);

        // --- progress bar ------------------------------------------------
        let (bx, by, bw, bh) = (380.0, 22.0, 520.0, 16.0);
        rrect(bx - 8.0, by - 8.0, bw + 16.0, bh + 16.0, 8.0, panel);
        rrect(bx, by, bw, bh, 5.0, Color::from_hex(0x2a2a30));
        let t = (d.distance_m / LEVEL_LENGTH_M).clamp(0.0, 1.0);
        if t > 0.0 {
            gradient_h(bx, by, bw * t, bh, shade(amber, 0.8), amber);
        }
        for k in 1..(LEVEL_LENGTH_M / 1000.0) as i32 {
            let x = bx + bw * k as f32 / (LEVEL_LENGTH_M / 1000.0);
            draw_rectangle(x - 0.5, by + 3.0, 1.0, bh - 6.0, alpha(BLACK, 0.45));
        }
        rrect_lines(bx, by, bw, bh, 5.0, 1.5, alpha(ink, 0.35));
        let mx = bx + bw * t;
        fill_convex(&[vec2(mx, by - 2.0), vec2(mx + 6.0, by - 9.0), vec2(mx - 6.0, by - 9.0)], ink);
        self.text_right(&format!("{:.2} km", d.distance_m / 1000.0), bx - 18.0, by + 14.0, 20, ink);
        self.text(&format!("{:.0} km", LEVEL_LENGTH_M / 1000.0), bx + bw + 18.0, by + 14.0, 20, dim);

        // --- location / score (top left) -----------------------------------
        rrect(14.0, 14.0, 250.0, 62.0, 8.0, panel);
        self.text(d.theme.city, 26.0, 40.0, 24, ink);
        self.text_c(d.theme.country, 26.0, 60.0, 15, dim);
        self.text_c("SCORE", 180.0, 40.0, 13, dim);
        self.text(&format!("{}", d.score), 180.0, 62.0, 20, amber);

        // --- time (top right) --------------------------------------------
        rrect(VW - 150.0, 14.0, 136.0, 62.0, 8.0, panel);
        self.text_c("TIME", VW - 138.0, 36.0, 13, dim);
        self.text(&fmt_time(d.elapsed), VW - 138.0, 64.0, 26, ink);

        // --- speedometer (bottom right) -------------------------------------
        let (cx, cy, r) = (VW - 112.0, VH - 108.0, 76.0);
        draw_circle(cx, cy, r + 10.0, panel);
        draw_circle_lines(cx, cy, r + 10.0, 2.0, alpha(ink, 0.18));
        let a0 = 135.0f32.to_radians();
        let sweep = 270.0f32.to_radians();
        let ang = |v: f32| a0 + sweep * (v / MAX_SPEED).clamp(0.0, 1.0);
        // Red zone arc.
        let steps = 24;
        for i in 0..steps {
            let v0 = 130.0 + 30.0 * i as f32 / steps as f32;
            let v1 = 130.0 + 30.0 * (i + 1) as f32 / steps as f32;
            let (s0, c0) = ang(v0).sin_cos();
            let (s1, c1) = ang(v1).sin_cos();
            draw_line(cx + c0 * (r - 2.0), cy + s0 * (r - 2.0), cx + c1 * (r - 2.0), cy + s1 * (r - 2.0), 5.0, alpha(Color::from_hex(0xd8342a), 0.8));
        }
        let mut v = 0.0;
        while v <= MAX_SPEED + 0.1 {
            let a = ang(v);
            let (s, c) = a.sin_cos();
            let major = (v as i32) % 40 == 0;
            let len = if major { 12.0 } else { 6.0 };
            draw_line(cx + c * r, cy + s * r, cx + c * (r - len), cy + s * (r - len), if major { 2.5 } else { 1.2 }, ink);
            if major {
                self.text_center(&format!("{}", v as i32), cx + c * (r - 24.0), cy + s * (r - 24.0) + 5.0, 13, dim);
            }
            v += 10.0;
        }
        let a = ang(d.speed);
        let (s, c) = a.sin_cos();
        draw_line(cx - c * 10.0, cy - s * 10.0, cx + c * (r - 14.0), cy + s * (r - 14.0), 3.0, Color::from_hex(0xff5a3c));
        draw_circle(cx, cy, 6.0, ink);
        draw_circle(cx, cy, 3.0, Color::from_hex(0x222226));
        self.text_center(&format!("{:.0}", d.speed), cx, cy + 44.0, 30, ink);
        self.text_c_center("km/h", cx, cy + 60.0, 13, dim);

        // --- damage and weapon (bottom left) --------------------------------
        let (px, py) = (14.0, VH - 100.0);
        rrect(px, py, 300.0, 86.0, 8.0, panel);
        self.text_c("DAMAGE", px + 14.0, py + 22.0, 13, dim);
        rrect(px + 14.0, py + 30.0, 200.0, 12.0, 4.0, Color::from_hex(0x2a2a30));
        if d.damage > 0.0 {
            let dc = mix(Color::from_hex(0xf0a132), Color::from_hex(0xd8342a), d.damage);
            rrect(px + 14.0, py + 30.0, 200.0 * d.damage.clamp(0.0, 1.0), 12.0, 4.0, dc);
        }
        rrect_lines(px + 14.0, py + 30.0, 200.0, 12.0, 4.0, 1.2, alpha(ink, 0.3));
        self.text_c("WEAPON", px + 14.0, py + 64.0, 13, dim);
        rrect(px + 80.0, py + 50.0, 206.0, 26.0, 5.0, Color::from_hex(0x2a2a30));
        rrect_lines(px + 80.0, py + 50.0, 206.0, 26.0, 5.0, 1.2, alpha(ink, 0.3));
        match &d.weapon {
            Some(w) => {
                let col = if w.active { Color::from_hex(0xffe27a) } else { amber };
                self.text(w.name, px + 90.0, py + 68.0, 16, col);
                let dd = measure_text(&w.detail, Some(&self.font_c), 14, 1.0);
                self.text_c(&w.detail, px + 282.0 - dd.width, py + 68.0, 14, dim);
                let fill = Color::from_hex(if w.fraction < 0.25 { 0xd8342a } else { 0xf0a132 });
                rrect(px + 92.0, py + 74.0, 180.0, 3.0, 1.5, alpha(BLACK, 0.5));
                rrect(px + 92.0, py + 74.0, 180.0 * w.fraction.clamp(0.0, 1.0), 3.0, 1.5, fill);
                if w.manual {
                    self.text_c("SPACE", px + 236.0, py + 22.0, 13, dim);
                }
            }
            None => self.text_c("none  ·  pick up a crate", px + 92.0, py + 68.0, 15, dim),
        }
        if d.nitro > 0.0 {
            let t = d.nitro / NITRO_SECONDS;
            let (nx, ny) = (VW / 2.0 - 80.0, VH - 52.0);
            rrect(nx, ny, 160.0, 30.0, 8.0, panel);
            self.text_center("NITRO", VW / 2.0, ny + 21.0, 20, alpha(Color::from_hex(0x7ad0ff), 0.7 + 0.3 * (d.nitro * 12.0).sin()));
            rrect(nx + 10.0, ny + 25.0, 140.0 * t, 3.0, 1.5, Color::from_hex(0x7ad0ff));
        }
    }
}
