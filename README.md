# Pixbots-3D

Rust-native, MechWarrior-feel 3D sibling of [Pixbots-G](https://github.com/Utility-SOC/Pixbots-G): the same hex-grid garage and energy
framework, driven from a decoupled-torso mech on a tabletop in a game shop. Custom OpenGL stack (winit, glutin, glow), built for a
weak integrated GPU, with a server-authoritative fixed-tick sim so co-op can come later.

- Plan: [docs/PLAN.md](docs/PLAN.md). Research: [docs/RESEARCH.md](docs/RESEARCH.md). Progress board: [docs/CHECKPOINTS.json](docs/CHECKPOINTS.json).
- Layout: `crates/pixbots_sim` (pure simulation), `crates/pixbots_app` (window, input, renderer shell), `tools/` (checks and perf gate), `perf/` (baseline).
- Needs a sibling checkout of Pixbots-G at `../Pixbots-G` (path dependency on its `rust_ext/pixbots_core`).

## Run
    cargo build --release
    target/release/pixbots            # W/S throttle, A/D strafe, Q/E turn legs, mouse torso, F3 stats, Esc quit
    tools/room.sh 10                  # 10 s windowed benchmark, prints ROOM_SUMMARY
    tools/check.sh                    # unit tests + determinism/perf gate

## Playing
    target/release/pixbots --map l    # the L-shaped table; one enemy per wave (--enemies N, 0 = growing waves)

Keys (all rebindable in `actions.rs` for now; the Keys page is queued): **W/S** engine power, **A/D** strafe, **Q/E** turn the legs,
mouse aims the torso, **left click / Space** fire, **right click** zoom, **Shift** jumpjets, **1-4** weapons (kinetic, vortex, explosive,
nuclear), **K** next camera, **Tab** garage, **Enter** start the next wave, **T** torso lock, **R** throttle mode, **X** stop, **V** aim mode,
**F1** free camera, **F2** mouse capture, **F3** stats, **Y** ask Frank for a tip, **U** the "I know this" stamp, **Esc** quit.
In the garage, once the plates lie flat: the mouse moves a cursor over them, **A/D** swing the view round.

## Looks and variants (for approval; defaults are unchanged)
    --theme mat|felt|dungeon|gothic|scifi|city|dust        terrain
    --room none|shop|rails|corner|skyline|farm|crypt       the game shop (or a backdrop) around the table
    --shape standard|knight|grunt|hulk|titan|skirmisher|brawler|nova     the player's primary shape ("Voxelbots")
    --look plain|studs|pins|clay                           how the cubes are dressed
    --frank a|b [--intro]                                  Frank's tips (and his first-garage scene) in voice A or B
    --cutscene PATH [--cutscene-at SECONDS]                play a scene file (Pixbots-G scene JSON works as it is)
    --garage [--garage-u 0..1] [--garage-cursor X,Y]       open in the garage; hold the roll at a point; place the cursor

Contact sheets and the decision table: [review/INDEX.md](review/INDEX.md). The queue of what to do next: [docs/WISHLIST.md](docs/WISHLIST.md).
Design notes: [Voxelbots](docs/VOXELBOTS.md), [Frank](docs/FRANK.md), [dream-game complaints](docs/DREAM_GAME.md), [tracks](docs/TRACKS.md).
