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
