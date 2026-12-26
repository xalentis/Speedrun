//! Full-screen post-processing applied when the scene is blitted to the
//! window: heat shimmer, warm colour grade, vignette and film grain.

use macroquad::miniquad::{ShaderSource, UniformDesc, UniformType};
use macroquad::prelude::*;

pub struct Post {
    mat: Material,
}

const VERTEX: &str = r#"#version 100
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

const FRAGMENT: &str = r#"#version 100
precision mediump float;
varying lowp vec4 color;
varying lowp vec2 uv;
uniform sampler2D Texture;
uniform float time;
uniform float shimmer;
uniform float wrecked;
uniform float heat;
uniform float cold;
uniform float still;

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

void main() {
    vec2 p = uv;
    // Texture v runs bottom-to-top, so the road near the car is low v.
    // Only the road wobbles, never the HUD panels in the corners.
    float low = smoothstep(0.08, 0.3, uv.y) * (1.0 - smoothstep(0.55, 0.9, uv.y));
    float road = smoothstep(0.24, 0.34, uv.x) * (1.0 - smoothstep(0.66, 0.76, uv.x));
    float wobble = sin(uv.y * 95.0 + time * 9.0) * cos(uv.x * 37.0 - time * 5.0);
    float amp = ((0.0012 * shimmer * low) + 0.0022 * heat * low) * road;
    p.x += wobble * amp;
    p.y += sin(uv.x * 61.0 + time * 7.0) * amp * 0.6;
    vec3 c = texture2D(Texture, p).rgb;

    // Warm, slightly punchy grade.
    float l = dot(c, vec3(0.299, 0.587, 0.114));
    c = mix(vec3(l), c, 1.14);
    c = (c - 0.5) * 1.07 + 0.5;
    // Warm in the tropics; crisp, blue-white and brighter in the snow.
    c *= mix(vec3(1.05, 1.0, 0.93), vec3(0.99, 1.01, 1.06), cold);
    c += mix(vec3(0.025, 0.012, 0.0), vec3(0.03, 0.035, 0.05), cold);

    // A wreck drains the colour.
    c = mix(c, vec3(l) * 0.85, wrecked * 0.55);

    // Vignette.
    vec2 d = uv - 0.5;
    d.x *= 1.15;
    float v = 1.0 - dot(d, d) * mix(0.85, 0.35, cold);
    c *= clamp(v, 0.0, 1.0);

    // Grain.
    float g = hash(floor(uv * vec2(640.0, 360.0)) + fract(time * 7.0) * 13.0) - 0.5;
    c += g * 0.03 * (1.0 - still);

    gl_FragColor = vec4(c, 1.0) * color;
}"#;

impl Post {
    pub fn new() -> Option<Post> {
        let mat = load_material(
            ShaderSource::Glsl { vertex: VERTEX, fragment: FRAGMENT },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("time", UniformType::Float1),
                    UniformDesc::new("shimmer", UniformType::Float1),
                    UniformDesc::new("wrecked", UniformType::Float1),
                    UniformDesc::new("heat", UniformType::Float1),
                    UniformDesc::new("cold", UniformType::Float1),
                    UniformDesc::new("still", UniformType::Float1),
                ],
                ..Default::default()
            },
        );
        match mat {
            Ok(mat) => Some(Post { mat }),
            Err(e) => {
                eprintln!("post-processing shader failed to compile, drawing plain: {:?}", e);
                None
            }
        }
    }

    /// `still` freezes the frame for a screenshot: no shimmer, no grain.
    pub fn begin(&self, time: f32, shimmer: f32, wrecked: f32, heat: f32, cold: f32, still: bool) {
        let still = if still { 1.0f32 } else { 0.0 };
        self.mat.set_uniform("time", time);
        self.mat.set_uniform("still", still);
        let (shimmer, heat) = if still > 0.5 { (0.0, 0.0) } else { (shimmer, heat) };
        self.mat.set_uniform("cold", cold);
        self.mat.set_uniform("shimmer", shimmer);
        self.mat.set_uniform("wrecked", wrecked);
        self.mat.set_uniform("heat", heat);
        gl_use_material(&self.mat);
    }

    pub fn end(&self) {
        gl_use_default_material();
    }
}
