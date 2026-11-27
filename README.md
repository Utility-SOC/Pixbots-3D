# Pixbots

**A toy-table war in the back of a game shop.** Build a boxy little war machine hex by hex in Frank's garage, then fight it out on a tabletop
against waves of bots that learn how you play. Every paint and kit is earned, never sold. Family-friendly.

A Rust game on a custom OpenGL stack (winit, glutin, glow), built to run on an Intel HD 4000 laptop. A deterministic fixed-tick sim, so
co-op can come later. Sibling of the Godot prototype [Pixbots-G](https://github.com/Utility-SOC/Pixbots-G), whose rules core was copied in
on 2026-11-24. This repo builds on its own.

Status: **early alpha** (0.1.0-alpha). itch.io first, then Steam ([store copy](docs/STORE_PAGE.md),
[Steam feature grid](docs/STEAM_FEATURE_GRID.md)).

## Play it
**Download** a build from the [Releases](../../releases) page (Linux and Windows zips, made by CI from each version tag), or from the newest
run's artifacts under [Actions](../../actions). Unzip and start `pixbots` (Linux) or `pixbots.exe` (Windows). Every system is on by default (vehicles,
power-ups, bosses and more; heat is experimental and off: `--heat`). `play-classic.sh` / `.bat` (or `--classic`) turns them all off; `--no-vehicles` and the like turn one off. The zip's README.txt has the controls and where the save lives.

**Linux needs** glibc 2.35 or newer (Ubuntu 22.04, Mint 21, Fedora 36), OpenGL 3.3 and ALSA. **Windows needs** Windows 10 64-bit and
OpenGL 3.3.

## Build it
    cargo build --release -p pixbots_app
    target/release/pixbots                 # a player's launch: the title screen
    tools/play.sh                          # the same, rebuilding first if the source changed (the desktop shortcuts use it)

Linux packages: `clang mold libasound2-dev libx11-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev`. `.cargo/config.toml` links with mold.
Delete that file if you don't have mold. Windows: a stable Rust toolchain is enough (MSVC).

## Release it
- **Locally:** `tools/package_release.sh [VERSION]` makes `target/dist/pixbots-VERSION-linux-x86_64.zip`, and the Windows zip as well when
  `x86_64-pc-windows-gnu` and MinGW (`sudo apt install mingw-w64`) are installed.
- **On GitHub:** every push to `main` runs the tests and builds both zips as artifacts
  ([.github/workflows/ci.yml](.github/workflows/ci.yml)). Push a tag to publish a release with both zips attached:

      git tag v0.1.0-alpha.1 && git push origin v0.1.0-alpha.1

  This works on a private repo too: GitHub's free plan includes Actions minutes (Windows minutes count double).
- **Store art:** `tools/store/make_capsules.py` (Steam capsules and the itch.io cover from the game's key art), `tools/trailer/capture.sh` (trailer
  footage from scripted runs), `cargo run --release -p pixbots_audio --example export_wav -- OUT` (every sound and three music loops as WAV).

## Controls (all rebindable in Settings, Esc)
**W/S** engine power, **A/D** strafe, **Q/E** turn the legs, **mouse** aims the torso, **left click** fire, **F** second fire group, **[ ]**
switch fire group, **right click** zoom, **Shift** jumpjets, **Tab** garage, **Enter** start the next wave, **G / 5** use / pick a power-up,
**K** next camera, **H** hide the HUD, **F1** free camera, **F2** mouse capture, **F3** stats, **F9** photo mode, **Y** ask Frank for a tip,
**U** the "I know this" stamp, **Esc** pause menu.

## For development
    tools/check.sh                         # unit tests and the determinism / perf gate
    python3 -I tools/perf_gate.py 0 --hash-only
    target/release/pixbots --scenario "until fighting; kill; until cleared; shot cleared" --shot /tmp/s.ppm   # drive the real game and photograph it
    target/release/pixbots --kpi-learn 64 --kpi-waves 20                           # does the AI that learns you actually bite? (paired seeds)

Test switches (`--shot`, `--scenario`, the benches) always play on a throwaway save. The plan and the queue are in
[docs/EXEC_PLAN.md](docs/EXEC_PLAN.md), the feature table toward Steam in [docs/FEATURE_TABLE.md](docs/FEATURE_TABLE.md), and the older
roadmap in [docs/ROADMAP.md](docs/ROADMAP.md).

- `crates/pixbots_sim`: the pure, deterministic simulation (waves, bots, vehicles, power-ups, the AI).
- `crates/pixbots_director`: the War Room, which learns the player across runs.
- `crates/pixbots_build`: builds, the hex garage, energy flow, meshes and tables.
- `crates/pixbots_audio`: procedural sound effects and music (no audio files).
- `crates/pixbots_app`: window, input, renderer, HUD, menus.
- `config/`: the game's data, moddable (`tools/modtools.sh`).

Everything here is the author's; no licence is granted yet (all rights reserved).
