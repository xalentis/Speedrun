mod actors;
mod ambient;
mod audio;
mod car;
mod consts;
mod curve;
mod game;
mod hud;
mod levels;
mod obstacles;
mod particles;
mod pickups;
mod post;
mod rng;
mod road;
mod scenery;
mod sprites;
mod surface;
mod theme;
mod util;

use consts::*;
use macroquad::prelude::*;

fn window_conf() -> Conf {
    Conf {
        window_title: "Speedrun".to_owned(),
        window_width: VW as i32,
        window_height: VH as i32,
        window_resizable: true,
        high_dpi: false,
        ..Default::default()
    }
}

struct Args {
    auto: bool,
    shot: Option<String>,
    frames: u32,
    start_m: f32,
    level: usize,
    weapon: Option<String>,
    nitro: bool,
    find: Option<String>,
    dump_music: Option<String>,
}

fn parse_args() -> Args {
    let mut a = Args { auto: false, shot: None, frames: 120, start_m: 0.0, level: 0, weapon: None, nitro: false, find: None, dump_music: None };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--auto" => a.auto = true,
            "--shot" => a.shot = it.next(),
            "--frames" => a.frames = it.next().and_then(|s| s.parse().ok()).unwrap_or(120),
            "--start" => a.start_m = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0),
            "--weapon" => a.weapon = it.next(),
            "--nitro" => a.nitro = true,
            "--find" => a.find = it.next(),
            "--dump-music" => a.dump_music = it.next(),
            "--level" => a.level = it.next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(1).saturating_sub(1),
            _ => {}
        }
    }
    a
}

#[macroquad::main(window_conf)]
async fn main() {
    let args = parse_args();
    if let Some(path) = &args.dump_music {
        std::fs::write(path, audio::music_wav()).expect("write music wav");
        println!("wrote backing track to {}", path);
        std::process::exit(0);
    }
    let mut game = game::Game::new(args.auto, args.start_m, args.level).await;
    if std::env::var("SPEEDRUN_COUNT_FEATURES").is_ok() {
        let mut counts = std::collections::HashMap::new();
        let chunks = (consts::LEVEL_LENGTH_M * consts::PX_PER_M / consts::CHUNK_H) as i64;
        for idx in 0..chunks {
            let plan = scenery::plan(idx, &game.theme);
            let name = match plan.feature.as_ref().map(|f| f.kind) {
                Some(scenery::Feature::River { .. }) => "river",
                Some(scenery::Feature::Rail) => "rail",
                Some(scenery::Feature::Crossroad { .. }) => "cross",
                Some(scenery::Feature::SideRoad { .. }) => "side",
                None => "none",
            };
            *counts.entry(name).or_insert(0) += 1;
        }
        println!("features over {} chunks: {:?}", chunks, counts);
        std::process::exit(0);
    }
    game.debug_loadout(args.weapon.as_deref(), args.nitro);
    if let Some(f) = &args.find {
        game.debug_find_feature(f);
    }
    let mut acc = 0.0f32;
    let mut frame: u32 = 0;
    let mut draw_ms_total = 0.0f32;
    let mut draw_ms_max = 0.0f32;
    loop {
        let dt = get_frame_time().min(0.1);
        acc += dt;
        game.handle_keys();
        // Fixed-step simulation; in screenshot mode advance deterministically
        // and freeze the world on the capture frame so the shot is a still.
        let capture = args.shot.is_some() && frame + 1 >= args.frames;
        game.still = capture;
        if capture {
            // no tick: the frame is drawn from the state as it stands
        } else if args.shot.is_some() {
            for _ in 0..2 {
                game.tick(DT);
            }
        } else {
            while acc >= DT {
                game.tick(DT);
                acc -= DT;
            }
        }
        let t0 = std::time::Instant::now();
        game.draw();
        if args.shot.is_some() && t0.elapsed().as_secs_f32() > 0.01 {
            eprintln!("slow frame {}: draw {:.1} ms", frame, t0.elapsed().as_secs_f32() * 1000.0);
        }
        draw_ms_total += t0.elapsed().as_secs_f32() * 1000.0;
        if frame > 10 {
            draw_ms_max = draw_ms_max.max(t0.elapsed().as_secs_f32() * 1000.0);
        }

        frame += 1;
        if args.shot.is_some() && frame % 50 == 0 {
            eprintln!("frame {} draw {:.1} ms {}", frame, t0.elapsed().as_secs_f32() * 1000.0, game.debug_counts());
        }
        if let Some(path) = &args.shot {
            if frame >= args.frames {
                get_screen_data().export_png(path);
                println!("saved {} (draw avg {:.2} ms, max after warm-up {:.2} ms over {} frames)", path, draw_ms_total / frame as f32, draw_ms_max, frame);
                std::process::exit(0);
            }
        }
        next_frame().await
    }
}
