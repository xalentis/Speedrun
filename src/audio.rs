//! All sound is synthesised at startup into WAV buffers: no audio assets.
//! Loops (skid, flame, city ambience, the backing track) run continuously at
//! volume 0 and are faded by the game; everything else is a one-shot.

use crate::rng::Rng;
use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, PlaySoundParams, Sound};
use std::collections::HashMap;

const SR: u32 = 44100;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sfx {
    Horn,
    Thud,
    Crash,
    Smash,
    Splash,
    Coin,
    Note,
    Crate,
    Spanner,
    Nitro,
    Moo,
    Oof,
    ShieldUp,
    Burn,
    Finish,
    Wreck,
    Start,
    KerbBump,
    Scatter,
    Snort,
    ScooterHorn,
    WireSnap,
    Zap,
    LogHit,
    LogDrop,
}

pub struct Audio {
    pub muted: bool,
    skid: Sound,
    skid_vol: f32,
    flame: Sound,
    flame_vol: f32,
    ambience: Sound,
    ambience_vol: f32,
    music: Sound,
    music_vol: f32,
    music_on: bool,
    sfx: HashMap<Sfx, Sound>,
    master: f32,
}

impl Audio {
    pub async fn load() -> Audio {
        let mut sfx = HashMap::new();
        let list: Vec<(Sfx, Vec<f32>)> = vec![
            (Sfx::Horn, horn()),
            (Sfx::Thud, thud()),
            (Sfx::Crash, crash()),
            (Sfx::Smash, smash()),
            (Sfx::Splash, splash()),
            (Sfx::Coin, coin()),
            (Sfx::Note, note()),
            (Sfx::Crate, crate_knock()),
            (Sfx::Spanner, spanner()),
            (Sfx::Nitro, nitro()),
            (Sfx::Moo, moo()),
            (Sfx::Oof, oof()),
            (Sfx::ShieldUp, shield_up()),
            (Sfx::Burn, burn()),
            (Sfx::Finish, fanfare()),
            (Sfx::Wreck, wreck()),
            (Sfx::Start, start_beep()),
            (Sfx::KerbBump, kerb_bump()),
            (Sfx::Scatter, boing()),
            (Sfx::Snort, snort()),
            (Sfx::ScooterHorn, scooter_horn()),
            (Sfx::WireSnap, wire_snap()),
            (Sfx::Zap, zap()),
            (Sfx::LogHit, log_hit()),
            (Sfx::LogDrop, log_drop()),
        ];
        for (k, samples) in list {
            if let Ok(s) = load_sound_from_bytes(&wav_bytes(&samples)).await {
                sfx.insert(k, s);
            }
        }
        let skid = load_sound_from_bytes(&wav_bytes(&skid_loop())).await.expect("skid");
        let flame = load_sound_from_bytes(&wav_bytes(&flame_loop())).await.expect("flame");
        let ambience = load_sound_from_bytes(&wav_bytes(&ambience_loop())).await.expect("ambience");
        let music = load_sound_from_bytes(&music_wav()).await.expect("music");
        for s in [&skid, &flame, &ambience, &music] {
            play_sound(s, PlaySoundParams { looped: true, volume: 0.0 });
        }
        Audio { muted: false, skid, skid_vol: 0.0, flame, flame_vol: 0.0, ambience, ambience_vol: 0.0, music, music_vol: 0.0, music_on: false, sfx, master: 1.0 }
    }

    /// Whether the backing track should play.
    pub fn set_music(&mut self, on: bool) {
        self.music_on = on;
    }

    pub fn play(&self, s: Sfx, volume: f32) {
        if self.muted {
            return;
        }
        if let Some(snd) = self.sfx.get(&s) {
            play_sound(snd, PlaySoundParams { looped: false, volume: (volume * self.master).clamp(0.0, 1.0) });
        }
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
    }

    /// Fade the loops toward what the car is doing. Call once per frame.
    pub fn update(&mut self, dt: f32, skid: f32, flame: bool, ambience: bool) {
        let m = if self.muted { 0.0 } else { self.master };
        let skid_target = skid.clamp(0.0, 1.0) * 0.5;
        self.skid_vol += (skid_target - self.skid_vol) * (10.0 * dt).min(1.0);
        set_sound_volume(&self.skid, self.skid_vol * m);
        let flame_target = if flame { 0.7 } else { 0.0 };
        self.flame_vol += (flame_target - self.flame_vol) * (14.0 * dt).min(1.0);
        set_sound_volume(&self.flame, self.flame_vol * m);
        let amb_target = if ambience { 0.12 } else { 0.0 };
        self.ambience_vol += (amb_target - self.ambience_vol) * (2.0 * dt).min(1.0);
        set_sound_volume(&self.ambience, self.ambience_vol * m);
        let music_target = if self.music_on { 0.4 } else { 0.0 };
        self.music_vol += (music_target - self.music_vol) * (2.0 * dt).min(1.0);
        set_sound_volume(&self.music, self.music_vol * m);
    }
}

// ---------------------------------------------------------------------------
// Synthesis helpers
// ---------------------------------------------------------------------------

fn wav_bytes(samples: &[f32]) -> Vec<u8> {
    let n = samples.len() as u32;
    let data_len = n * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SR.to_le_bytes());
    out.extend_from_slice(&(SR * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32000.0) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn secs(d: f32) -> usize {
    (d * SR as f32) as usize
}

struct Lp {
    y: f32,
}
impl Lp {
    fn new() -> Self {
        Lp { y: 0.0 }
    }
    fn run(&mut self, x: f32, cutoff: f32) -> f32 {
        let a = 1.0 - (-std::f32::consts::TAU * cutoff / SR as f32).exp();
        self.y += a * (x - self.y);
        self.y
    }
}

/// Exponential decay envelope.
fn decay(t: f32, rate: f32) -> f32 {
    (-t * rate).exp()
}

/// Attack/release envelope over a fixed duration.
fn ar(t: f32, dur: f32, attack: f32, release: f32) -> f32 {
    let a = (t / attack).min(1.0);
    let r = ((dur - t) / release).clamp(0.0, 1.0);
    a * r
}

fn saw(ph: f32) -> f32 {
    2.0 * (ph - (ph + 0.5).floor())
}
fn square(ph: f32) -> f32 {
    if ph.fract() < 0.5 {
        1.0
    } else {
        -1.0
    }
}
fn sine(ph: f32) -> f32 {
    (ph * std::f32::consts::TAU).sin()
}

fn normalize(mut v: Vec<f32>, peak: f32) -> Vec<f32> {
    let m = v.iter().fold(0.0f32, |m, s| m.max(s.abs())).max(1e-5);
    for s in &mut v {
        *s = *s / m * peak;
    }
    v
}

fn skid_loop() -> Vec<f32> {
    let n = secs(0.5);
    let mut rng = Rng::new(5);
    let (mut lp, mut lp2) = (Lp::new(), Lp::new());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        // Band-pass by subtracting two low-passes, with a squeal wobble.
        let hi = lp.run(x, 2600.0 + (t * 23.0 * std::f32::consts::TAU).sin() * 500.0);
        let lo = lp2.run(x, 900.0);
        out.push((hi - lo) * (0.8 + 0.2 * (t * 40.0 * std::f32::consts::TAU).sin()));
    }
    normalize(out, 0.7)
}

fn flame_loop() -> Vec<f32> {
    let n = secs(0.6);
    let mut rng = Rng::new(6);
    let mut lp = Lp::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        let roar = 0.75 + 0.25 * (t * 17.0 * std::f32::consts::TAU).sin() * (t * 5.0 * std::f32::consts::TAU).cos();
        out.push(lp.run(x, 1400.0) * roar);
    }
    normalize(out, 0.8)
}

fn ambience_loop() -> Vec<f32> {
    let n = secs(4.0);
    let mut rng = Rng::new(7);
    let mut lp = Lp::new();
    let mut out = vec![0.0; n];
    for i in 0..n {
        let x = rng.f32() * 2.0 - 1.0;
        out[i] = lp.run(x, 350.0) * 0.6;
    }
    // Faint distant blips, well below the music.
    for _ in 0..3 {
        let start = (rng.f32() * 0.9 * n as f32) as usize;
        let len = secs(rng.range(0.08, 0.25));
        let f = rng.range(300.0, 900.0);
        for j in 0..len {
            let t = j as f32 / SR as f32;
            let idx = start + j;
            if idx < n {
                out[idx] += sine(t * f) * 0.02 * ar(t, len as f32 / SR as f32, 0.01, 0.05);
            }
        }
    }
    normalize(out, 0.5)
}

fn horn() -> Vec<f32> {
    let dur = 0.38;
    let n = secs(dur);
    let mut lp = Lp::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let vib = 1.0 + 0.01 * (t * 40.0).sin();
        let s = square(t * 523.0 * vib) * 0.5 + square(t * 659.0 * vib) * 0.5 + saw(t * 261.0) * 0.2;
        out.push(lp.run(s, 1800.0) * ar(t, dur, 0.01, 0.06));
    }
    normalize(out, 0.6)
}

fn thud() -> Vec<f32> {
    let dur = 0.22;
    let n = secs(dur);
    let mut rng = Rng::new(11);
    let mut lp = Lp::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        let s = lp.run(x, 500.0) * decay(t, 18.0) + sine(t * 70.0) * decay(t, 14.0) * 0.8;
        out.push(s);
    }
    normalize(out, 0.9)
}

fn crash() -> Vec<f32> {
    let dur = 0.7;
    let n = secs(dur);
    let mut rng = Rng::new(12);
    let mut lp = Lp::new();
    let partials: Vec<f32> = (0..5).map(|_| rng.range(700.0, 3200.0)).collect();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        let mut s = lp.run(x, 1200.0) * decay(t, 7.0) * 1.2 + sine(t * 55.0) * decay(t, 6.0);
        for (k, f) in partials.iter().enumerate() {
            s += sine(t * f) * decay(t, 9.0 + k as f32 * 3.0) * 0.12;
        }
        out.push(s);
    }
    normalize(out, 1.0)
}

fn smash() -> Vec<f32> {
    let dur = 0.45;
    let n = secs(dur);
    let mut rng = Rng::new(13);
    let mut lp = Lp::new();
    let mut out = vec![0.0; n];
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        out[i] = lp.run(x, 2500.0) * decay(t, 9.0);
    }
    // Splinter crackles.
    for _ in 0..25 {
        let at = (rng.f32() * 0.6 * n as f32) as usize;
        let amp = rng.range(0.3, 1.0);
        for j in 0..40 {
            if at + j < n {
                out[at + j] += (rng.f32() * 2.0 - 1.0) * amp * (1.0 - j as f32 / 40.0);
            }
        }
    }
    normalize(out, 0.9)
}

fn splash() -> Vec<f32> {
    let dur = 0.35;
    let n = secs(dur);
    let mut rng = Rng::new(14);
    let (mut lp, mut lp2) = (Lp::new(), Lp::new());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        let hi = lp.run(x, 5000.0) - lp2.run(x, 1500.0);
        out.push(hi * ar(t, dur, 0.03, 0.2));
    }
    normalize(out, 0.6)
}

fn coin() -> Vec<f32> {
    let dur = 0.3;
    let n = secs(dur);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let f = if t < 0.08 { 1318.0 } else { 1760.0 };
        out.push((sine(t * f) + sine(t * f * 2.0) * 0.3) * decay(if t < 0.08 { t } else { t - 0.08 }, 12.0));
    }
    normalize(out, 0.5)
}

fn note() -> Vec<f32> {
    let dur = 0.42;
    let n = secs(dur);
    let notes = [880.0, 1108.0, 1318.0, 1760.0];
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let k = ((t / 0.09) as usize).min(3);
        let lt = t - k as f32 * 0.09;
        out.push((sine(t * notes[k]) + sine(t * notes[k] * 2.0) * 0.25) * decay(lt, 10.0));
    }
    normalize(out, 0.5)
}

fn crate_knock() -> Vec<f32> {
    let dur = 0.16;
    let n = secs(dur);
    let mut rng = Rng::new(15);
    let mut lp = Lp::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        out.push(lp.run(x, 900.0) * decay(t, 40.0) + sine(t * 190.0) * decay(t, 25.0) * 0.7);
    }
    normalize(out, 0.7)
}

fn spanner() -> Vec<f32> {
    let dur = 0.4;
    let n = secs(dur);
    let mut rng = Rng::new(16);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let tick = if i < 200 { rng.f32() * 2.0 - 1.0 } else { 0.0 };
        out.push(sine(t * 1250.0) * decay(t, 9.0) * 0.6 + sine(t * 2930.0) * decay(t, 14.0) * 0.4 + tick);
    }
    normalize(out, 0.6)
}

fn nitro() -> Vec<f32> {
    let dur = 0.9;
    let n = secs(dur);
    let mut rng = Rng::new(17);
    let mut lp = Lp::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        let cutoff = 300.0 + 5000.0 * (t / dur);
        let whoosh = lp.run(x, cutoff);
        let rise = sine(t * (200.0 + 900.0 * t / dur)) * 0.3;
        out.push((whoosh + rise) * ar(t, dur, 0.15, 0.3));
    }
    normalize(out, 0.7)
}

fn moo() -> Vec<f32> {
    let dur = 0.7;
    let n = secs(dur);
    let mut lp = Lp::new();
    let mut out = Vec::with_capacity(n);
    let mut ph = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let f = 115.0 - 30.0 * (t / dur) + 4.0 * (t * 6.0 * std::f32::consts::TAU).sin();
        ph += f / SR as f32;
        let raw = saw(ph) * 0.7 + square(ph * 0.5) * 0.3;
        // Mouth opening then closing: a formant sweep.
        let cutoff = 250.0 + 900.0 * (t / dur * std::f32::consts::PI).sin();
        out.push(lp.run(raw, cutoff) * ar(t, dur, 0.08, 0.2));
    }
    normalize(out, 0.75)
}

fn oof() -> Vec<f32> {
    let dur = 0.18;
    let n = secs(dur);
    let mut rng = Rng::new(18);
    let mut lp = Lp::new();
    let mut out = Vec::with_capacity(n);
    let mut ph = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let f = 320.0 - 170.0 * (t / dur);
        ph += f / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        out.push((saw(ph) * 0.6 + lp.run(x, 1200.0) * 0.4) * ar(t, dur, 0.01, 0.08));
    }
    normalize(out, 0.6)
}

/// Shield up: a rising shimmer that settles into a soft hum.
fn shield_up() -> Vec<f32> {
    let dur = 0.6;
    let n = secs(dur);
    let mut out = Vec::with_capacity(n);
    let mut ph = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let f = 300.0 + 900.0 * (t / 0.25).min(1.0);
        ph += f / SR as f32;
        let shimmer = sine(ph) * 0.5 + sine(ph * 2.0) * 0.25 + sine(ph * 3.0) * 0.12;
        let hum = sine(t * 110.0) * 0.3 * (t / 0.2).min(1.0);
        out.push((shimmer + hum) * ar(t, dur, 0.02, 0.25));
    }
    normalize(out, 0.6)
}

fn burn() -> Vec<f32> {
    let dur = 0.5;
    let n = secs(dur);
    let mut rng = Rng::new(20);
    let mut lp = Lp::new();
    let mut out = vec![0.0; n];
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        out[i] = lp.run(x, 800.0) * ar(t, dur, 0.04, 0.3);
    }
    for _ in 0..30 {
        let at = (rng.f32() * n as f32) as usize;
        for j in 0..25 {
            if at + j < n {
                out[at + j] += (rng.f32() * 2.0 - 1.0) * 0.6 * (1.0 - j as f32 / 25.0);
            }
        }
    }
    normalize(out, 0.7)
}

fn fanfare() -> Vec<f32> {
    let notes = [(523.0, 0.15), (659.0, 0.15), (784.0, 0.15), (1046.0, 0.55)];
    let total: f32 = notes.iter().map(|n| n.1).sum();
    let n = secs(total);
    let mut lp = Lp::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let mut acc = 0.0;
        let mut k = 0;
        let mut lt = t;
        while k < notes.len() - 1 && lt >= notes[k].1 {
            lt -= notes[k].1;
            acc += notes[k].1;
            k += 1;
        }
        let _ = acc;
        let (f, d) = notes[k];
        let s = square(t * f) * 0.4 + saw(t * f * 0.5) * 0.3 + sine(t * f * 2.0) * 0.2;
        out.push(lp.run(s, 2500.0) * ar(lt, d, 0.01, 0.1));
    }
    normalize(out, 0.6)
}

fn wreck() -> Vec<f32> {
    let dur = 1.3;
    let n = secs(dur);
    let mut rng = Rng::new(21);
    let mut lp = Lp::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        let cutoff = 2500.0 * decay(t, 3.0) + 120.0;
        out.push(lp.run(x, cutoff) * decay(t, 2.5) * 1.3 + sine(t * 45.0) * decay(t, 3.0) * 0.8);
    }
    normalize(out, 1.0)
}

fn start_beep() -> Vec<f32> {
    let dur = 0.14;
    let n = secs(dur);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        out.push(square(t * 880.0) * ar(t, dur, 0.005, 0.05) * 0.4);
    }
    out
}

fn kerb_bump() -> Vec<f32> {
    let dur = 0.12;
    let n = secs(dur);
    let mut rng = Rng::new(22);
    let mut lp = Lp::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        out.push(lp.run(x, 350.0) * decay(t, 30.0) + sine(t * 90.0) * decay(t, 25.0) * 0.6);
    }
    normalize(out, 0.7)
}

fn boing() -> Vec<f32> {
    let dur = 0.3;
    let n = secs(dur);
    let mut out = Vec::with_capacity(n);
    let mut ph = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let f = 420.0 - 180.0 * (t / dur) + 40.0 * (t * 30.0).sin() * decay(t, 6.0);
        ph += f / SR as f32;
        out.push((sine(ph) + sine(ph * 2.0) * 0.3) * decay(t, 8.0));
    }
    normalize(out, 0.5)
}

// ---------------------------------------------------------------------------
// Stage-specific one-shots
// ---------------------------------------------------------------------------

/// Water buffalo: a deep wet grunt with a snorted exhale.
fn snort() -> Vec<f32> {
    let dur = 0.75;
    let n = secs(dur);
    let mut rng = Rng::new(41);
    let (mut lp, mut lp2) = (Lp::new(), Lp::new());
    let mut out = Vec::with_capacity(n);
    let mut ph = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let f = 62.0 - 18.0 * (t / dur) + 3.0 * (t * 9.0 * std::f32::consts::TAU).sin();
        ph += f / SR as f32;
        let grunt = (saw(ph) * 0.6 + square(ph * 0.5) * 0.3) * ar(t, 0.45, 0.06, 0.15) * if t < 0.45 { 1.0 } else { 0.0 };
        let x = rng.f32() * 2.0 - 1.0;
        let breath = lp.run(x, 900.0 + 1500.0 * ((t - 0.4) / 0.35).clamp(0.0, 1.0)) * if t > 0.38 { ar(t - 0.38, 0.37, 0.03, 0.15) } else { 0.0 };
        out.push(lp2.run(grunt, 420.0) * 1.2 + breath * 0.7);
    }
    normalize(out, 0.85)
}

/// Scooter horn: a thin, nasal double meep.
fn scooter_horn() -> Vec<f32> {
    let dur = 0.32;
    let n = secs(dur);
    let mut lp = Lp::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let gate = if t < 0.12 || (t > 0.17 && t < 0.3) { 1.0 } else { 0.0 };
        let lt = if t < 0.17 { t } else { t - 0.17 };
        let s = square(t * 1046.0) * 0.5 + square(t * 1318.0) * 0.4 + saw(t * 523.0) * 0.2;
        out.push(lp.run(s, 3200.0) * gate * ar(lt, 0.12, 0.005, 0.03));
    }
    normalize(out, 0.5)
}

/// Wire snap: a sharp crack followed by a twang as the cable whips.
fn wire_snap() -> Vec<f32> {
    let dur = 0.6;
    let n = secs(dur);
    let mut rng = Rng::new(42);
    let (mut lp, mut lp2) = (Lp::new(), Lp::new());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        let crack = (lp.run(x, 6000.0) - lp2.run(x, 1200.0)) * decay(t, 60.0) * 2.0;
        let twang = sine(t * (180.0 + 90.0 * decay(t, 6.0))) * decay(t, 5.0) * 0.5 + sine(t * 540.0) * decay(t, 9.0) * 0.2;
        out.push(crack + twang);
    }
    normalize(out, 0.9)
}

/// Zap: a crackling 50 Hz buzz with sparks on top.
fn zap() -> Vec<f32> {
    let dur = 0.45;
    let n = secs(dur);
    let mut rng = Rng::new(43);
    let mut lp = Lp::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let buzz = square(t * 50.0) * 0.5 + square(t * 100.0) * 0.3 + saw(t * 1500.0) * 0.15 * (t * 37.0).sin().abs();
        let x = rng.f32() * 2.0 - 1.0;
        let spark = if rng.chance(0.08) { x } else { 0.0 } * 0.8;
        out.push(lp.run(buzz, 2600.0) * ar(t, dur, 0.01, 0.12) + spark * ar(t, dur, 0.01, 0.2));
    }
    normalize(out, 0.75)
}

/// Log hit: a deep wooden thud with a short hollow knock.
fn log_hit() -> Vec<f32> {
    let dur = 0.5;
    let n = secs(dur);
    let mut rng = Rng::new(44);
    let mut lp = Lp::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        let thud = lp.run(x, 260.0) * decay(t, 14.0) * 1.5 + sine(t * 58.0) * decay(t, 9.0);
        let knock = sine(t * 310.0) * decay(t, 30.0) * 0.5 + sine(t * 470.0) * decay(t, 40.0) * 0.3;
        out.push(thud + knock);
    }
    normalize(out, 1.0)
}

/// Log drop: a rattle of timber sliding off a flatbed and bouncing.
fn log_drop() -> Vec<f32> {
    let dur = 0.7;
    let n = secs(dur);
    let mut rng = Rng::new(45);
    let mut lp = Lp::new();
    let mut out = vec![0.0; n];
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.f32() * 2.0 - 1.0;
        out[i] = lp.run(x, 800.0) * ar(t, 0.3, 0.02, 0.2) * 0.5;
    }
    for k in 0..4 {
        let at = secs(0.2 + k as f32 * 0.12);
        for j in 0..secs(0.12) {
            let t = j as f32 / SR as f32;
            if at + j < n {
                out[at + j] += (sine(t * 240.0) + sine(t * 390.0) * 0.5) * decay(t, 22.0) * (0.9 - k as f32 * 0.18);
            }
        }
    }
    normalize(out, 0.8)
}

// ---------------------------------------------------------------------------
// Music: one 80s arcade style backing track, a chiptune take on the Bob Marley
// tune "Iron Lion Zion". B minor, 124 BPM, 16 bars that loop seamlessly:
//   bars 1-4   intro tag      F#m | E | D | Bm A Bm     (horn riff on a pulse lead)
//   bars 5-8   verse vamp     Bm | D | A | Em           (arpeggios, lead rests)
//   bars 9-16  chorus         D | A | Bm | Bm  (x2)     (the "Iron / Lion / Zion" hook)
// Voices: plucked-string lead (Karplus-Strong), 12.5% pulse arpeggio, 25% pulse
// offbeat skank (the reggae stab), triangle+sub bass, noise drums with a swept kick.
// ---------------------------------------------------------------------------

const BPM: f32 = 124.0;
const BARS: usize = 16;

/// Pulse wave with the given duty cycle.
fn pulse(ph: f32, duty: f32) -> f32 {
    if ph.fract() < duty {
        1.0
    } else {
        -1.0
    }
}

/// NES-style triangle wave.
fn tri(ph: f32) -> f32 {
    4.0 * (ph.fract() - 0.5).abs() - 1.0
}

/// Karplus-Strong plucked string: a noise burst circulating in a delay line
/// with averaging, which rings like a guitar. `tone` 0..1 darkens the pluck.
fn pluck(f: f32, dur: f32, tone: f32, seed: u64) -> Vec<f32> {
    let period = (SR as f32 / f).round().max(2.0) as usize;
    let mut rng = Rng::new(seed);
    let mut lp = Lp::new();
    let mut buf: Vec<f32> = (0..period).map(|_| lp.run(rng.f32() * 2.0 - 1.0, 1200.0 + 4000.0 * (1.0 - tone))).collect();
    let n = secs(dur);
    let mut out = Vec::with_capacity(n);
    let decay_per = 0.996f32;
    for i in 0..n {
        let a = buf[i % period];
        let b = buf[(i + 1) % period];
        let y = 0.5 * (a + b) * decay_per;
        buf[i % period] = y;
        let t = i as f32 / SR as f32;
        out.push(y * ((dur - t) / 0.06).clamp(0.0, 1.0));
    }
    out
}

fn midi(m: i32) -> f32 {
    440.0 * 2f32.powf((m - 69) as f32 / 12.0)
}

/// Chord voicings as MIDI note numbers (three notes around octave 4).
fn chord_notes(name: &str) -> [i32; 3] {
    match name {
        "Bm" => [59, 62, 66],
        "D" => [62, 66, 69],
        "A" => [57, 61, 64],
        "Em" => [64, 67, 71],
        "F#m" => [61, 66, 69],
        "E" => [64, 68, 71],
        _ => [59, 62, 66],
    }
}

fn chord_root(name: &str) -> i32 {
    match name {
        "Bm" => 35,
        "D" => 38,
        "A" => 33,
        "Em" => 40,
        "F#m" => 42,
        "E" => 40,
        _ => 35,
    }
}

/// The chord on each beat (BARS * 4 entries).
fn chord_chart() -> Vec<&'static str> {
    let mut c = Vec::with_capacity(BARS * 4);
    let bar = |c: &mut Vec<&'static str>, n: &'static str| c.extend([n; 4]);
    // Intro tag.
    bar(&mut c, "F#m");
    bar(&mut c, "E");
    bar(&mut c, "D");
    c.extend(["Bm", "Bm", "A", "Bm"]);
    // Verse vamp.
    for n in ["Bm", "D", "A", "Em"] {
        bar(&mut c, n);
    }
    // Chorus, twice.
    for _ in 0..2 {
        for n in ["D", "A", "Bm", "Bm"] {
            bar(&mut c, n);
        }
    }
    c
}

/// Lead line as (step, length in steps, MIDI note). Steps are 16ths; a bar is 16.
fn lead_line() -> Vec<(usize, usize, i32)> {
    let mut v = Vec::new();
    let b = |bar: usize, step: usize| bar * 16 + step;
    // Intro: a horn-style riff that leans on each chord root.
    v.extend([(b(0, 0), 3, 78), (b(0, 4), 2, 81), (b(0, 6), 4, 78), (b(0, 12), 2, 76)]);
    v.extend([(b(1, 0), 3, 76), (b(1, 4), 2, 80), (b(1, 6), 4, 76), (b(1, 12), 2, 74)]);
    v.extend([(b(2, 0), 3, 74), (b(2, 4), 2, 78), (b(2, 6), 4, 74), (b(2, 12), 2, 71)]);
    v.extend([(b(3, 0), 4, 71), (b(3, 6), 2, 69), (b(3, 8), 2, 71), (b(3, 12), 2, 74), (b(3, 14), 2, 76)]);
    // Chorus hook, twice over bars 8-15. "I'm gonna be" pickup, then
    // "I-ron like a Li-on in Zi-on" with a falling two-note cell on each rhyme.
    let hook = |v: &mut Vec<(usize, usize, i32)>, bar: usize, last: bool| {
        v.extend([
            (b(bar, 0), 2, 78),  // I-
            (b(bar, 2), 2, 76),  // ron
            (b(bar, 4), 1, 74),  // like
            (b(bar, 5), 1, 74),  // a
            (b(bar, 6), 2, 78),  // Li-
            (b(bar, 8), 2, 76),  // on
            (b(bar, 10), 2, 74), // in
            (b(bar, 12), 2, 76), // Zi-
            (b(bar, 14), 6, 71), // on (held into the next bar)
        ]);
        if last {
            // Tail: climb back up to set the loop going again.
            v.extend([(b(bar + 1, 8), 2, 74), (b(bar + 1, 10), 2, 76), (b(bar + 1, 12), 4, 78)]);
        } else {
            // "I'm gonna be" pickup into the next hook.
            v.extend([(b(bar + 1, 10), 2, 69), (b(bar + 1, 12), 2, 71), (b(bar + 1, 14), 2, 74)]);
        }
    };
    // Pickup into the first hook at the end of the verse.
    v.extend([(b(7, 10), 2, 69), (b(7, 12), 2, 71), (b(7, 14), 2, 74)]);
    hook(&mut v, 8, false);
    hook(&mut v, 10, false);
    hook(&mut v, 12, false);
    hook(&mut v, 14, true);
    v
}

pub fn music_track() -> Vec<f32> {
    let beat = 60.0 / BPM;
    let step = beat / 4.0;
    let steps = BARS * 16;
    let n = (steps as f32 * step * SR as f32).round() as usize;
    let mut out = vec![0.0f32; n];
    let mut rng = Rng::new(1992);
    let chart = chord_chart();
    let at = |s: usize| (s as f32 * step * SR as f32) as usize;

    // Helper: add a tone with a simple envelope, wrapping at the loop end.
    let add = |out: &mut Vec<f32>, start: usize, dur: f32, gain: f32, f: &mut dyn FnMut(f32) -> f32| {
        let ln = (dur * SR as f32) as usize;
        for j in 0..ln {
            let t = j as f32 / SR as f32;
            out[(start + j) % n] += f(t) * gain;
        }
    };

    // Lead: plucked string, doubled with a slightly detuned second string for body,
    // an octave below the written line, with a quiet echo.
    let mix = |out: &mut Vec<f32>, start: usize, samples: &[f32], gain: f32| {
        for (j, v) in samples.iter().enumerate() {
            out[(start + j) % n] += v * gain;
        }
    };
    for (k, (s, len, m)) in lead_line().into_iter().enumerate() {
        let f = midi(m - 12);
        let dur = (len as f32 * step * 1.3).max(0.35);
        let a = pluck(f, dur, 0.55, 300 + k as u64);
        let b = pluck(f * 1.003, dur, 0.7, 600 + k as u64);
        mix(&mut out, at(s), &a, 0.55);
        mix(&mut out, at(s), &b, 0.35);
        mix(&mut out, at(s) + secs(step * 3.0), &a, 0.14);
    }

    // Arpeggio: 12.5% pulse running up the chord in 16ths, verse and chorus only.
    for s in 64..steps {
        let notes = chord_notes(chart[s / 4]);
        let pat = [0, 1, 2, 1];
        let m = notes[pat[s % 4]] + 12;
        let f = midi(m);
        let dur = step * 0.8;
        let gain = if s < 128 { 0.11 } else { 0.08 };
        add(&mut out, at(s), dur, gain, &mut |t| pulse(t * f, 0.125) * ar(t, dur, 0.002, 0.04));
    }

    // Skank: short 25% pulse chord stabs on the offbeat 8ths.
    for s in (2..steps).step_by(4) {
        let notes = chord_notes(chart[s / 4]);
        let dur = step * 1.1;
        for m in notes {
            let f = midi(m);
            add(&mut out, at(s), dur, 0.07, &mut |t| pulse(t * f, 0.25) * decay(t, 22.0));
        }
    }

    // Bass: triangle with a sine sub an octave down and a little saw edge.
    // Root on 1 and 3, fifth on the "and" of 2 and 4, with pushes back to the root.
    for s in (0..steps).step_by(2) {
        let root = chord_root(chart[s / 4]);
        let (m, beats) = match s % 16 {
            0 | 8 => (Some(root), 1.5),
            4 | 12 => (Some(root + 7), 0.9),
            6 => (Some(root), 0.9),
            14 => (Some(root + 12), 0.9),
            _ => (None, 0.0),
        };
        if let Some(m) = m {
            let f = midi(m);
            let dur = step * 2.0 * beats;
            add(&mut out, at(s), dur, 0.9, &mut |t| {
                let env = ar(t, dur, 0.004, 0.1);
                (tri(t * f) * 0.6 + sine(t * f * 0.5) * 0.5 + saw(t * f) * 0.12) * env
            });
        }
    }

    // Drums: swept kick on 1 and 3, noise snare on 2 and 4, closed hats on 8ths
    // with an open hat on the offbeat, and a little 16th shuffle in the chorus.
    for s in 0..steps {
        let start = at(s);
        if s % 8 == 0 {
            add(&mut out, start, 0.14, 0.9, &mut |t| sine(t * (130.0 - 70.0 * (t / 0.14))) * decay(t, 26.0));
        }
        if s % 8 == 4 {
            let mut lp = Lp::new();
            let mut r = Rng::new(7 + s as u64);
            add(&mut out, start, 0.16, 0.5, &mut |t| {
                let x = r.f32() * 2.0 - 1.0;
                lp.run(x, 3500.0) * decay(t, 22.0) + sine(t * 190.0) * decay(t, 40.0) * 0.4
            });
        }
        let hat = s % 2 == 0 || (s >= 128 && rng.chance(0.35));
        if hat {
            let open = s % 4 == 2;
            let (mut lp, mut lp2) = (Lp::new(), Lp::new());
            let mut r = Rng::new(99 + s as u64);
            let d = if open { 0.09 } else { 0.035 };
            let g = if open { 0.2 } else { 0.14 };
            add(&mut out, start, d, g, &mut |t| {
                let x = r.f32() * 2.0 - 1.0;
                (lp.run(x, 9000.0) - lp2.run(x, 5000.0)) * decay(t, if open { 28.0 } else { 70.0 })
            });
        }
    }

    // Soften the very top end, then leave headroom for the game's one-shots.
    let mut lp = Lp::new();
    for v in &mut out {
        *v = lp.run(*v, 7000.0);
    }
    normalize(out, 0.7)
}

/// The backing track as a WAV file, for auditioning outside the game.
pub fn music_wav() -> Vec<u8> {
    wav_bytes(&music_track())
}
