# Integrating `pixbots_modes` into Pixbots-3D

This crate (`plugins/pixbots_modes`) implements a complete, deterministic game-mode plugin architecture and CPU-bot solo runner **without modifying any core game file**. Below are the exact, file-by-file integration steps to adopt this plugin architecture into the main workspace when ready.

---

## 1. Add `pixbots_modes` to the Workspace

1. In root [`Cargo.toml`](../../Cargo.toml), add `"plugins/pixbots_modes"` to `workspace.members`.
2. Add `pixbots_modes = { path = "../../plugins/pixbots_modes" }` to:
   - `crates/pixbots_net/Cargo.toml`
   - `crates/pixbots_app/Cargo.toml`
   - (Optional) `crates/pixbots_tools/Cargo.toml` for mode config validation.

---

## 2. Wire `ModePlugin` into `pixbots_net` (Multiplayer Server & Setup)

### A. Protocol & Lobby Metadata (`crates/pixbots_net/src/msg.rs`, `discover.rs`, `lobby.rs`)
- Add `pub mode: String` (the `ModeId::slug()`, e.g. `"arena_brawl"`) and `pub cpu_fill: bool` to:
  - `Settings` (`crates/pixbots_net/src/msg.rs`)
  - `ServerInfo` (`crates/pixbots_net/src/discover.rs`) so the LAN & Lobby server browser displays the mode name and player/bot counts.
  - `Control::Start` (`crates/pixbots_net/src/msg.rs`) so joining clients construct the exact same `Box<dyn ModePlugin>` from `(seed, mode, entrants)`.
- Bump `NET_VERSION` in `crates/pixbots_net/src/lib.rs` from `2` to `3`.
- If you want >16 players on heavy community servers, raise the `.clamp(2, 16)` in `crates/pixbots_net/src/server.rs:130` (e.g. `2..=32`).

### B. World & Match Loop (`crates/pixbots_net/src/setup.rs`, `server.rs`)
- Replace `setup::world(seed, entrants)` with `ModeRunner::new(build_plugin(mode_id), seats, seed)` (or have `setup::world_with_mode` delegate to `ModePlugin::world_setup` + `seat_spawns`).
- In `server.rs`:
  - When `Match` ticks (`60 Hz`), fill any empty seats (when `cpu_fill` is enabled) with `SeatKind::CpuBot` using `pixbots_modes::cpu_bots::CpuBotBrain`.
  - Because `CpuBotBrain` is 100% deterministic from `(seed, slot, tick, mechs, objectives)`, **CPU bots run identically on the server and every client without sending extra network packets** (or the server can include their `PlayerCommand` in the tick bundle).
  - Replace the deathmatch-only winner check in `server.rs` with `runner.outcome` (`ModePlugin::outcome()`).
  - Forward `ModeAction::RespawnSeat`, `SpawnBot`, `SpawnVehicle`, and `EndMatch` to `runner.world` (already implemented in `pixbots_modes::runner::ModeRunner`).

---

## 3. Wire `ModePlugin` into `pixbots_app` (Solo Play, LAN Client & HUD)

### A. Solo Play Menu & CPU Bots (`crates/pixbots_app/src/main.rs`, `newgame.rs`)
- Add a **"MODES / SOLO"** entry on the title/new-game menu listing `pixbots_modes::all_metadata()`.
- When the player picks a mode and clicks Play:
  - Build `seats = pixbots_modes::cpu_bots::solo_seats_for(plugin.as_ref(), Some(player_build), selected_skill)`.
  - Hold a `ModeRunner` in `App` (alongside or instead of the single-player `World`), stepping `runner.step(&[human_cmd])` each sim tick.
  - Read `runner.world.snapshot()` into `Renderer::draw(...)` — all existing 3D bot, terrain, vehicle, shot, and particle rendering works automatically.

### B. Mode HUD & Objectives (`crates/pixbots_app/src/hud.rs`, `renderer.rs`)
- Pass `runner.hud()` (`ModeHudState`) into `HudFrame`:
  - Render `hud.banner` in the top banner slot.
  - Render `hud.team_scores` in the scoreboard / top-right corner.
  - Project `hud.objectives` (`ModeObjective { label, pos, radius, progress }`) as 3D ground rings + edge-of-screen arrows (reusing the existing `zones` / `extraction.arrow` HUD code in `renderer.rs`).
- Bind a key (e.g., `F5` / `1`–`2` in-mode) to emit `ModeEvent::PlayerSpend { slot: 0, option }` for `XHeroSiege` (buy turret / repair core) and `PvpLaneDefense` (send mercenary wave).

### C. Garage Ghosts & Daily Table Persistence (`crates/pixbots_app/src/lan.rs`, `pixbots_net/src/lobby.rs`)
- **Garage Ghosts:** Add `upload_ghost` / `get_ghost` ops to `pixbots_net/src/lobby.rs` storing `(player_name, build_json, paint, elo)` on the lobby server. Feed the downloaded build into `seats[1]` of `GarageGhostsPlugin`, and POST the match result back to update Elo.
- **Daily Table:** Seed `DailyTablePlugin` with `YYYYMMDD` from UTC date and submit the final `outcome.team_scores[0].1` to a `daily_score` endpoint on the lobby server.

### D. LAN Multiplayer Parity Gaps (from `docs/archive/HANDOFF_2026-11-29.md`)
- Currently `World`'s `shield`, `cloak`, `gadgets`, and `drones` are single-player (`mechs[0]`) fields. To make all 10 modes support full player builds in PvP/Co-op:
  - Move `cloak`, `shield`, `gadgets`, and `decoy` from scalar fields on `World` into `Vec<...>` indexed by `seat.slot` (just like `mounts` and `jumpjets` already are).

---

## 4. Optional: Exposing Mode Rules in `pixbots_tools` (Modtools)

To let modders create custom modes/maps/player-count presets without touching Rust:
1. Add a `config/tables/modes.json` schema (mode id, `max_players`, `score_limit`, `time_limit_secs`, `wave_count`, `scale_per_player`, `cpu_fill_skill`, `terrain_family` / `terrain_file`).
2. Add `config/tables/modes.json` to `pixbots_tools::edit` (it will automatically appear in the **Files** tab, or can get a dedicated **Modes** tab in `crates/pixbots_tools/src/gui.rs`).
3. Include `modes.json` in `pixbots_net::setup::fingerprint()` so modded servers only seat clients with matching mode rules.

---

## 5. Architecture Summary

```
  pixbots_app (HUD + Input)  /  pixbots_net (Server + Lockstep)
                     │
                     ▼
        pixbots_modes::runner::ModeRunner
         ├── Box<dyn ModePlugin>   (10 modes in src/modes/)
         ├── Vec<CpuBotBrain>      (ai::command_for + objective nav)
         └── pixbots_sim::World    (unchanged deterministic 60Hz sim)
```
