//! Drawing and maths helpers. Shapes that need alpha are built as single
//! meshes so overlapping primitives never double-blend.
#![allow(dead_code)]

use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Move `cur` toward `target` by at most `step`.
pub fn approach(cur: f32, target: f32, step: f32) -> f32 {
    if cur < target {
        (cur + step).min(target)
    } else {
        (cur - step).max(target)
    }
}

pub fn shade(c: Color, f: f32) -> Color {
    Color::new((c.r * f).clamp(0.0, 1.0), (c.g * f).clamp(0.0, 1.0), (c.b * f).clamp(0.0, 1.0), c.a)
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(lerp(a.r, b.r, t), lerp(a.g, b.g, t), lerp(a.b, b.b, t), lerp(a.a, b.a, t))
}

fn col_u8(c: Color) -> [u8; 4] {
    [
        (c.r * 255.0).round() as u8,
        (c.g * 255.0).round() as u8,
        (c.b * 255.0).round() as u8,
        (c.a * 255.0).round() as u8,
    ]
}

pub fn vert(p: Vec2, c: Color) -> Vertex {
    Vertex { position: vec3(p.x, p.y, 0.0), uv: vec2(0.0, 0.0), color: col_u8(c), normal: Vec4::ZERO }
}

/// Fill a convex polygon with one colour as a single triangle fan.
/// Fills a star-shaped outline (every point visible from `c`) as a fan of
/// triangles from `c`. Unlike `fill_convex` the outline may have deep notches.
pub fn fill_star(c: Vec2, pts: &[Vec2], color: Color) {
    for i in 0..pts.len() {
        draw_triangle(c, pts[i], pts[(i + 1) % pts.len()], color);
    }
}

/// A jagged outline round `c`: `n` points alternating spikes and notches on an
/// `rx` by `ry` ellipse. Used for potholes and broken road surfaces.
pub fn jagged(r: &mut crate::rng::Rng, c: Vec2, rx: f32, ry: f32, n: usize) -> Vec<Vec2> {
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU + r.gauss() * 0.07;
            let jag = if i % 2 == 0 { 1.0 + r.range(0.0, 0.28) } else { 0.62 + r.range(0.0, 0.22) };
            vec2(c.x + a.cos() * rx * jag, c.y + a.sin() * ry * jag)
        })
        .collect()
}

pub fn fill_convex(points: &[Vec2], color: Color) {
    let n = points.len();
    if n < 3 {
        return;
    }
    let mut center = Vec2::ZERO;
    for p in points {
        center += *p;
    }
    center /= n as f32;
    let mut vertices = Vec::with_capacity(n + 1);
    vertices.push(vert(center, color));
    for p in points {
        vertices.push(vert(*p, color));
    }
    let mut indices = Vec::with_capacity(n * 3);
    for i in 0..n {
        indices.push(0u16);
        indices.push((1 + i) as u16);
        indices.push((1 + (i + 1) % n) as u16);
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

pub fn rrect_points(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<Vec2> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let segs = 6;
    let corners = [
        (x + w - r, y + r, -std::f32::consts::FRAC_PI_2),
        (x + w - r, y + h - r, 0.0),
        (x + r, y + h - r, std::f32::consts::FRAC_PI_2),
        (x + r, y + r, std::f32::consts::PI),
    ];
    let mut pts = Vec::with_capacity(4 * (segs + 1));
    for (cx, cy, a0) in corners {
        for i in 0..=segs {
            let a = a0 + std::f32::consts::FRAC_PI_2 * i as f32 / segs as f32;
            pts.push(vec2(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    pts
}

/// Rounded rectangle, alpha-safe.
pub fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    fill_convex(&rrect_points(x, y, w, h, r), color);
}

/// Rounded rectangle outline drawn as a thin ring of quads.
pub fn rrect_lines(x: f32, y: f32, w: f32, h: f32, r: f32, t: f32, color: Color) {
    let outer = rrect_points(x, y, w, h, r);
    let inner = rrect_points(x + t, y + t, w - 2.0 * t, h - 2.0 * t, (r - t).max(0.0));
    let n = outer.len();
    let mut vertices = Vec::with_capacity(n * 2);
    for i in 0..n {
        vertices.push(vert(outer[i], color));
        vertices.push(vert(inner[i], color));
    }
    let mut indices = Vec::with_capacity(n * 6);
    for i in 0..n {
        let a = (2 * i) as u16;
        let b = (2 * i + 1) as u16;
        let c = (2 * ((i + 1) % n)) as u16;
        let d = (2 * ((i + 1) % n) + 1) as u16;
        indices.extend_from_slice(&[a, b, c, b, d, c]);
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// Axis-aligned rectangle with a horizontal colour gradient (left -> right).
pub fn gradient_h(x: f32, y: f32, w: f32, h: f32, c0: Color, c1: Color) {
    let vertices = vec![
        vert(vec2(x, y), c0),
        vert(vec2(x + w, y), c1),
        vert(vec2(x + w, y + h), c1),
        vert(vec2(x, y + h), c0),
    ];
    draw_mesh(&Mesh { vertices, indices: vec![0, 1, 2, 0, 2, 3], texture: None });
}

/// Axis-aligned rectangle with a vertical colour gradient (top -> bottom).
pub fn gradient_v(x: f32, y: f32, w: f32, h: f32, c0: Color, c1: Color) {
    let vertices = vec![
        vert(vec2(x, y), c0),
        vert(vec2(x + w, y), c0),
        vert(vec2(x + w, y + h), c1),
        vert(vec2(x, y + h), c1),
    ];
    draw_mesh(&Mesh { vertices, indices: vec![0, 1, 2, 0, 2, 3], texture: None });
}

/// Quadrilateral given four corners in order, one colour.
pub fn quad(p: [Vec2; 4], color: Color) {
    fill_convex(&p, color);
}

/// Soft ellipse: a few concentric ellipses fading out, for blurry stains and glows.
pub fn soft_ellipse(x: f32, y: f32, rx: f32, ry: f32, color: Color, steps: usize) {
    for i in 0..steps {
        let t = 1.0 - i as f32 / steps as f32;
        draw_ellipse(x, y, rx * t, ry * t, 0.0, alpha(color, color.a / steps as f32 * 1.6));
    }
}

pub fn fmt_time(secs: f32) -> String {
    let m = (secs / 60.0).floor() as i32;
    let s = secs - m as f32 * 60.0;
    format!("{:02}:{:04.1}", m, s)
}
