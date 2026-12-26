//! Lightweight particle pool for dust, smoke and debris.

use crate::util::*;
use macroquad::prelude::*;

pub struct Particle {
    pub pos: Vec2, // x lateral, y world-forward
    pub vel: Vec2,
    pub life: f32,
    pub max_life: f32,
    pub size0: f32,
    pub size1: f32,
    pub c0: Color,
    pub c1: Color,
    pub drag: f32,
    /// Light-emitting: drawn additively (fire, sparks, mist, exhaust glow).
    pub additive: bool,
}

pub struct Particles {
    pub items: Vec<Particle>,
    soft: Texture2D,
    additive: Option<Material>,
}

const ADD_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
}"#;

const ADD_FRAGMENT: &str = r#"#version 100
precision mediump float;
varying lowp vec4 color;
varying lowp vec2 uv;
uniform sampler2D Texture;
void main() {
    vec4 t = texture2D(Texture, uv);
    gl_FragColor = vec4(color.rgb * t.a * color.a, t.a * color.a);
}"#;

impl Particles {
    pub fn new() -> Self {
        // A radial soft disc, baked once.
        let n = 64u16;
        let mut img = Image::gen_image_color(n, n, Color::new(1.0, 1.0, 1.0, 0.0));
        for y in 0..n {
            for x in 0..n {
                let dx = (x as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                let dy = (y as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                let d = (dx * dx + dy * dy).sqrt();
                let a = (1.0 - d).clamp(0.0, 1.0);
                let a = a * a * (3.0 - 2.0 * a);
                img.set_pixel(x as u32, y as u32, Color::new(1.0, 1.0, 1.0, a));
            }
        }
        let soft = Texture2D::from_image(&img);
        soft.set_filter(FilterMode::Linear);
        use macroquad::miniquad::{BlendFactor, BlendState, Equation, PipelineParams};
        let additive = load_material(
            macroquad::miniquad::ShaderSource::Glsl { vertex: ADD_VERTEX, fragment: ADD_FRAGMENT },
            MaterialParams {
                pipeline_params: PipelineParams {
                    color_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::One)),
                    alpha_blend: Some(BlendState::new(Equation::Add, BlendFactor::Zero, BlendFactor::One)),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .ok();
        Particles { items: Vec::with_capacity(2048), soft, additive }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn spawn(&mut self, p: Particle) {
        if self.items.len() < 4000 {
            self.items.push(p);
        }
    }

    pub fn update(&mut self, dt: f32) {
        for p in &mut self.items {
            p.pos += p.vel * dt;
            p.vel *= 1.0 - p.drag * dt;
            p.life -= dt;
        }
        self.items.retain(|p| p.life > 0.0);
    }

    pub fn draw(&self, to_screen: impl Fn(Vec2) -> Vec2) {
        // Normal (alpha-blended) particles: smoke, dust, debris.
        for p in &self.items {
            if p.additive {
                continue;
            }
            self.blit(p, &to_screen);
        }
        // Light-emitting particles add onto what is beneath them.
        if let Some(m) = &self.additive {
            gl_use_material(m);
        }
        for p in &self.items {
            if p.additive {
                self.blit(p, &to_screen);
            }
        }
        if self.additive.is_some() {
            gl_use_default_material();
        }
    }

    fn blit(&self, p: &Particle, to_screen: &impl Fn(Vec2) -> Vec2) {
        let t = 1.0 - (p.life / p.max_life).clamp(0.0, 1.0);
        let s = to_screen(p.pos);
        let r = lerp(p.size0, p.size1, t);
        let c = mix(p.c0, p.c1, t);
        draw_texture_ex(&self.soft, s.x - r, s.y - r, c, DrawTextureParams { dest_size: Some(vec2(r * 2.0, r * 2.0)), ..Default::default() });
    }
}
