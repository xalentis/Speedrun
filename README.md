# Speedrun

A top-down, vertically scrolling arcade driving game written in Rust with
[macroquad](https://github.com/not-fl3/macroquad). Drive 10 km through six
fictional places, from a chaotic South Asian city to an iced-over alpine pass,
dodging whatever wanders onto the road. One binary, no asset downloads: every
sprite, every road chunk and every sound is generated when the game starts.

![Title screen](screenshots/title.png)

## Stages

Pick any stage on the title screen with the arrow keys. At the finish line,
Enter rolls straight on to the next one.

| | |
| --- | --- |
| **1. Mahavalli, Republic of Dhantara**<br>Cows that stop dead in your lane, crowds that freeze mid-road, tuk tuks that swerve without warning, garbage heaps spilling off the kerb.<br><br>![Mahavalli](screenshots/mahavalli.png) | **2. Dombala, Republic of Kasamia**<br>A dirt road through open bush. Minibus taxis dive for the kerb and cut back in, zebra herds, rhinos that stand their ground, burning tyre barricades, burst water mains, gunmen on the verge.<br><br>![Dombala](screenshots/dombala.png) |
| **3. Ho Lanh, Vinh Tay Republic**<br>Dense tube-house streets under paper lanterns. Scooter packs weave through every gap, water buffalo will not move for you, potholes, and live wires that snap off their poles and fall across the road.<br><br>![Ho Lanh](screenshots/ho_lanh.png) | **4. San Pilar, Republic of Isla Dorada**<br>Slum streets in fiesta. Jeepneys die mid-lane and get pushed to the kerb or belch blinding smoke, tricycles everywhere, leaks and deep floods.<br><br>![San Pilar](screenshots/san_pilar.png) |
| **5. Rio Verde, Selva Alta**<br>A jungle road that switches between tarmac, dirt and floodwater without warning. Crocodiles, snakes, and lumber trucks that shed logs that roll back down the road at you.<br><br>![Rio Verde](screenshots/rio_verde.png) | **6. Kaltenbrunn, Hochtal Confederation**<br>An alpine pass in winter. Black ice and glazed lanes, rockfalls off the slope, goat herds, bears, tourist estates and snowploughs in no hurry at all.<br><br>![Kaltenbrunn](screenshots/kaltenbrunn.png) |

All places, countries and businesses are fictional.

## Features

- Six 10 km stages, each with its own palette, architecture, street life, traffic and hazards.
- Procedural everything: sprites are drawn with primitives into render targets at startup, road chunks are generated from a seed as you drive, and the whole soundtrack is synthesised in code.
- Curving roads, rivers with bridges, level crossings, side roads and crossroads that feed traffic into your lane.
- An 80s arcade chiptune backing track: a 16-bar loop in B minor at 124 BPM.
- Weapon crates (flamethrower, shield), nitro, spanners, coins and notes.
- A post-processing pass for heat shimmer, colour grade, vignette and grain.
- Pavements you can drive on, at a price.

## Build and run

You need Rust and a C toolchain. There are no assets to download.

### 1. Install Rust

**Windows**
1. Install the Visual Studio Build Tools from
   <https://visualstudio.microsoft.com/visual-cpp-build-tools/> and tick
   "Desktop development with C++" (this gives Rust the MSVC linker).
2. Download and run `rustup-init.exe` from <https://rustup.rs>, accept the
   defaults, then open a new terminal.

**macOS**
1. Install the command-line tools: `xcode-select --install`.
2. Install Rust: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`,
   accept the defaults, then open a new terminal.

**Linux (Debian/Ubuntu)**
1. `sudo apt install build-essential pkg-config libasound2-dev libx11-dev libxi-dev libgl1-mesa-dev`
2. Install Rust: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`,
   then open a new terminal.

Check it worked with `cargo --version`.

### 2. Build and play

```sh
git clone <this repository>
cd Speedrun
cargo run --release
```

The first build downloads the dependencies and takes a minute or two; after
that it is seconds. `--release` matters: the debug build is noticeably slower.

The finished program is `target/release/speedrun` (`speedrun.exe` on
Windows). It can be copied anywhere on its own; nothing else is needed.

**Common problems**
- *"linker not found" on Windows*: the Build Tools step was skipped.
- *"unable to find library -lasound" on Linux*: install `libasound2-dev`
  (the build script in `build.rs` also tries to work around a missing symlink).
- No sound on first run: check the system output device. M toggles mute.

## Controls

| Key | Action |
| --- | --- |
| Up / W | accelerate |
| Down / S | brake |
| Left / Right (A / D) | steer |
| Space | fire the flamethrower |
| P | pause |
| Esc | back to the menu |
| M | mute |
| Enter | start / next stage |
| Arrows (title screen) | choose a stage |

## How to play

- **Damage** is one bar. Hits scale with speed. Full bar = wrecked.
- **Score**: 10 per 100 m, +10 per animal or pedestrian passed cleanly, penalties per hit, a time bonus at the finish.
- **The pavement** is allowed but expensive: a jolt going up the kerb, walkers there can be hit like any pedestrian, carts, stalls and parked scooters smash (and stay smashed), trees, poles and bollards stop you dead.
- **The road curves.** Each stage has its own wander left and right, and the car drifts toward the outside of a bend unless you steer into it. Rails and bridge joints give you a jolt. Traffic pulls out of side roads as you reach them.

### Weapons and prizes

One weapon slot; picking up a new crate replaces what you had.

- **Flamethrower** (crate with a flame): hold Space, 6 seconds of fuel. Burns garbage, sets animals bolting off the road, and torches vehicles: the driver bails out and the wreck coasts to the kerb. Does nothing to people.
- **Shield** (crate with a blue bubble): no key needed. For 5 seconds a see-through bubble wraps the car and bumps everything aside with no damage to you, and every bump scores. People and light vehicles are launched off the road, animals are knocked to the verge, taxis, buses and trucks are shoved over, barricades, potholes, wires and bullets are shrugged off. It flickers in its last seconds.
- **Coins** (+50, in runs) and **notes** (+200).
- **Spanner**: repairs 25% damage. Turns up more often when you are battered.
- **Nitro**: 5 seconds at up to 160 km/h, over the normal 120 km/h cap.

### Stage by stage

<details>
<summary><strong>Mahavalli</strong></summary>

- **Cows** amble across and stop in a lane: heavy damage, near full stop.
- **Pedestrians** cross in groups and sometimes freeze mid-road: light damage, big speed loss. They tumble, sit dazed, then get up.
- **Tuk tuks** drive your way slower than you and swerve lanes: rear-ending costs medium damage and drops you to their speed; a side scrape shoves you.
- **Garbage** heaps sit at the kerb and spill into the outer lanes: damage, a big speed loss, debris everywhere. Burn them.
</details>

<details>
<summary><strong>Dombala</strong></summary>

- **Taxis** cruise, then dive for the kerb and brake with no warning to pick up passengers, then pull back out, straight into your lane if you are close behind. Flame torches them (everyone bails out). The shield shoves them aside.
- **Zebra** trot across in herds, each one checking its stride somewhere on the road before carrying on. Medium damage, big speed loss. Flame stampedes them.
- **Rhinos** plod across and then stand in a lane for a long time. The heaviest hit in the game and a near full stop. Flame moves them, slowly.
- **Buses** are slow, wide and immovable. Flame torches them; otherwise go around.
- **Tyre barricades** burn in a lane. Driving through one sets the car alight for a while.
- **Burst pipes** flood the road at the kerb: the car slides on the wet patch.
- **Gunmen** on the kerb take pot-shots as you approach: each hit is a small ping of damage. Flame scares them off, the shield launches them and deflects their bullets.
</details>

<details>
<summary><strong>Ho Lanh</strong></summary>

- **Scooters** come in packs, fast, changing lanes every couple of seconds and weaving inside their lane. Light collisions. Flame torches them, the shield launches them.
- **Water buffalo** are bigger and slower than cows and hit much harder. Flame spooks them.
- **Potholes** jolt you and cost a quarter of your speed. Nothing removes them, but the shield glides over them.
- **Live wires** spark on their pole as you approach, then snap and fall across the road. Driving over one is a "ZAP!". Go around the glowing end.
</details>

<details>
<summary><strong>San Pilar</strong></summary>

- **Jeepneys** cruise, then die mid-lane: hazard lights, a puff of smoke, passengers climb out and push it to the kerb over several seconds. Smoker jeepneys pour black exhaust that hides what is behind them. Flame torches, the shield shoves.
- **Tricycles** are slow, narrow lane vehicles. Flame torches, the shield launches.
- **Leaks** make a wet patch at the kerb. **Floods** are deep water across the whole road: speed bleeds to 60 and the car slides.
</details>

<details>
<summary><strong>Rio Verde</strong></summary>

- The road surface changes every stretch: **dirt** reduces grip and kicks up dust, **floodwater** bleeds speed toward 75 and makes steering vague. Watch for the broken tarmac edge.
- **Crocodiles** cross slowly, stop in a lane and snap. Heavy hit. Flame sends them off.
- **Snakes** dart across and cost a little damage and a big flinch.
- **Lumber trucks** are slow and shed logs. A log rolls back down the road toward you, slowing faster on dirt, then lies still. A rolling log is a heavy hit; a still one is a medium hit. Only the shield knocks a log away. Flame torches the truck.
- **Washouts** are potholes on the dirt.
</details>

<details>
<summary><strong>Kaltenbrunn</strong></summary>

- **Black ice** patches have no grip: the car slides until it is off them.
- **Iced road** sections glaze one lane for a short stretch and throw you sideways. They follow the curves, so look ahead.
- **Rockfalls** send boulders down the slope and across the road. A heavy hit; the shield bumps them aside.
- **Goats** skip across in herds. **Bears** are big, slow and stand their ground.
- **Tourists** drive slow estates, and **snowploughs** crawl along the lane, wide and immovable.
- Flame melts the ice and sends bears and goats back up the slope.
</details>

## Debug flags

```sh
# Drive automatically (no title screen), start 3 km in, save a screenshot
# after 120 frames and exit, printing draw timings and entity counts.
# The capture frame is a still: the world stops and the post shader drops
# its heat shimmer and film grain so the shot is pin sharp.
cargo run --release -- --auto --start 3000 --shot shot.png --frames 120
# Start with a weapon or nitro for testing.
cargo run --release -- --auto --weapon flame --nitro --shot shot.png
# Start on a given stage, or just before the first river / rail / cross / side road.
cargo run --release -- --level 2
cargo run --release -- --level 1 --find river
# Write the backing track to a WAV file.
cargo run --release -- --dump-music track.wav
```

`SPEEDRUN_NOPOST=1` bypasses the post-processing shader.

When running the screenshot mode from a script without a focused window, the
Mesa DRI3 swap can block forever waiting for the compositor. Run with
`LIBGL_DRI3_DISABLE=1 vblank_mode=0` to avoid that; it does not affect normal play.

## Project layout

| File | What it does |
| --- | --- |
| `src/consts.rs` | virtual resolution, road geometry, scale, shadow direction |
| `src/theme.rs` | everything a stage supplies: names, palettes, shop names, roof and kerb mixes, the obstacle spawn table and legend |
| `src/levels.rs` | the stage list shown on the title screen |
| `src/road.rs` | road chunks baked to textures; calls the scenery generator |
| `src/scenery.rs` | city blocks, pavement furniture, poles, wires, bunting, kites, rivers, crossings |
| `src/surface.rs`, `src/curve.rs` | road surface changes and the curve of the road |
| `src/ambient.rs` | live street life: walkers, dogs, stall smoke, crows |
| `src/obstacles.rs` | every hazard: spawning director, behaviour, collisions, weapon effects |
| `src/pickups.rs` | weapon crates, coins, notes, spanners, nitro |
| `src/car.rs` | arcade physics and the baked car sprite |
| `src/actors.rs` | shared top-down drawing of people, dogs, crows |
| `src/audio.rs` | synthesised sound effects and the chiptune backing track |
| `src/post.rs` | post-processing shader |
| `src/hud.rs`, `src/game.rs`, `src/particles.rs`, `src/sprites.rs`, `src/util.rs`, `src/rng.rs` | HUD, game states, particles, sprite baking, helpers |

Adding a stage is a new constructor in `src/theme.rs` plus a line in
`src/levels.rs`.

Audio uses ALSA on Linux. If linking fails with `unable to find library
-lasound`, the build script in `build.rs` symlinks the runtime library;
otherwise install `libasound2-dev`.

## Credits

© Gideon Vos 2026 · [linkedin.com/in/gideonvos](https://www.linkedin.com/in/gideonvos)

Made with Claude Opus 5.5.
