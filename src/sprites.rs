//! Bake a procedurally drawn sprite into a texture once at startup.

use macroquad::prelude::*;

/// Draws `draw` in a `w` x `h` local coordinate space into a render target
/// `scale` times larger, and returns it. The caller draws at native size; the
/// extra resolution gives smooth downscaled edges.
///
/// The whole `RenderTarget` is returned, not just its texture: draw calls are
/// queued until the end of the frame, and dropping the render pass before
/// then discards them, leaving an opaque black texture.
pub fn bake(w: f32, h: f32, scale: f32, draw: impl FnOnce()) -> RenderTarget {
    let rt = render_target((w * scale).ceil() as u32, (h * scale).ceil() as u32);
    rt.texture.set_filter(FilterMode::Linear);
    let cam = Camera2D { render_target: Some(rt.clone()), ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, w, h)) };
    set_camera(&cam);
    clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
    draw();
    set_default_camera();
    rt
}

/// Tileable speckle texture used as an overlay for asphalt and concrete grain.
/// Pixels are black or white with small alpha so it darkens and lightens the
/// surface beneath without tinting it.
pub fn noise_texture(size: u16, seed: u64, strength: f32) -> Texture2D {
    let mut rng = crate::rng::Rng::new(seed);
    let n = size as usize;
    let coarse = 16usize;
    let grid: Vec<f32> = (0..coarse * coarse).map(|_| rng.f32()).collect();
    let fine: Vec<f32> = (0..n * n).map(|_| rng.f32()).collect();
    let mut img = Image::gen_image_color(size, size, Color::new(0.0, 0.0, 0.0, 0.0));
    for y in 0..n {
        for x in 0..n {
            // Bilinear value noise over the coarse grid, wrapped so it tiles.
            let fx = x as f32 / n as f32 * coarse as f32;
            let fy = y as f32 / n as f32 * coarse as f32;
            let x0 = fx.floor() as usize % coarse;
            let y0 = fy.floor() as usize % coarse;
            let x1 = (x0 + 1) % coarse;
            let y1 = (y0 + 1) % coarse;
            let tx = fx.fract();
            let ty = fy.fract();
            let tx = tx * tx * (3.0 - 2.0 * tx);
            let ty = ty * ty * (3.0 - 2.0 * ty);
            let a = grid[y0 * coarse + x0];
            let b = grid[y0 * coarse + x1];
            let c = grid[y1 * coarse + x0];
            let d = grid[y1 * coarse + x1];
            let v = (a * (1.0 - tx) + b * tx) * (1.0 - ty) + (c * (1.0 - tx) + d * tx) * ty;
            let v = v * 0.55 + fine[y * n + x] * 0.45 - 0.5;
            let col = if v > 0.0 {
                Color::new(1.0, 1.0, 1.0, (v * 2.0 * strength).min(1.0))
            } else {
                Color::new(0.0, 0.0, 0.0, (-v * 2.0 * strength).min(1.0))
            };
            img.set_pixel(x as u32, y as u32, col);
        }
    }
    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Nearest);
    tex
}
