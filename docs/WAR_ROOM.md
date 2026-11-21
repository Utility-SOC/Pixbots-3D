# War Room: what the director learns about you (stages A and B built 2026-11-21, behind `--learn`)

Design and the review of G's system are in `LEARNING_WARROOM.md`. This file is what exists now.

## Use
`target/release/pixbots --learn` plans each wave from what the director has learned and saves `learned.json` after every wave. In the garage, `V` opens the War Room (`Esc` or `V` closes it). Headless: `--auto-waves` starts every wave by itself, `--fire` holds the trigger.
Default game: unchanged (random waves, no learning, no file).

| Key (War Room open) | Does |
|---|---|
| `1` `2` `3` | Threat board, Doctrines, Pressure |
| Up / Down | Select a row |
| Space (Doctrines) | Use the selected doctrine from the next wave plan |
| `E` (Doctrines) | Export the selected doctrine to `<data>/doctrines/<name>.json` |
| `I` (Doctrines) | Import every new `*.json` in that folder (untrusted: see below) |
| `X` (Doctrines) | Remove an imported doctrine (built-ins stay) |
| Enter, Tab, `A` `D` | Unchanged: start the wave, drive view, swing the view |

`<data>` is `~/.local/share/pixbots3d` (or `$PIXBOTS3D_DATA`). The window layer has no clipboard, so doctrines move as files, not as clipboard text.

## What it learns
- **Player model (port of G's `PlayerModel`).** Damage and kills by weapon style, two decayed memories (recent about 2.4 waves, slow about 23). When they diverge the player has changed style: counters retire and pressure halves ("times you surprised it" counts these). Pressure (0 to 4) ratchets up while you are barely scratched and falls when you are hurt. G's damage-mass floor of 300 is replaced by half the enemy hit points of a typical wave, so it follows this game's scale.
- **Fitness pool.** Each (enemy type, tactic) has a score, par-normalised so 100 is typical (damage to you per second alive). The director picks squads in proportion to the score, keeps 10 to 35 percent of picks random so it keeps trying things, gives a failing squad (5 trials, under 40) a token weight ("at risk"), and caps the pool at 256 entries.
- **Pressure never raises enemy stats.** It adds up to +20 percent to the wave size, unlocks harder tactics (pincer at 0.6, synchronized strike at 1.6), and raises curiosity. To ease it: change how you fight.

## Tactics (spawn geometry, arrival timing; the bots' own AI does the rest)
Swarm: one tight cluster from one bearing. Pincer: two halves on opposite flanks. Synchronized strike: a ring, with the nearer bots held back (at most 8 s) so all arrive together. Bearings are relative to where your torso faces when the wave starts. Spawn spots must be open ground at least 200 m away, else the classic random open spot is used, so a plan cannot wedge a bot into terrain.

## Doctrines (swappable AI profiles)
Balanced, Swarmers, Flankers, Alpha strike, plus up to 8 imports. A doctrine biases tactic choice, curiosity, wave size (0.7 to 1.3) and squad count (1 to 3). Imports are untrusted: 2 KB cap, malformed refused, numbers clamped, the name reduced to 24 printable ASCII characters, names unique and never shadowing a built-in, and a 3-wave probation during which the doctrine's pull is halved. Nothing in a file is ever executed.

## Where things live
- `crates/pixbots_director/` (pure; the sim depends on it): `plan.rs` (WavePlan, Tactic), `telemetry.rs`, `model.rs`, `pool.rs`, `doctrine.rs`, `director.rs` (next_wave, end_wave, learned.json with version, size cap and sanitising).
- `crates/pixbots_sim/src/world.rs`: `set_wave_plan`, `take_telemetry`, `spawn_plan`, `note_damage` (counted at damage events: no random draws, never hashed), synchronized-strike hold. A pending plan is folded into the state hash only while it exists, so the default hash is unchanged (`9d0b1a6bfe5fcda5`).
- `crates/pixbots_app/src/warroom.rs`: the panel, keys, export and import. `main.rs` `learn_frame`: learns and plans between waves, never inside the tick.

## Safety and honesty
- Local only. `learned.json` and doctrine files never leave the machine; "the makers collect telemetry" is story, not a feature.
- A `learned.json` that cannot be read is moved aside to `learned.json.bad`, never overwritten.
- Budget: learning plus planning on a full pool measured well under 1 ms per wave (limit 5 ms; asserted in a test).

## Not built yet (stages C and D, and gaps)
- Composition editors (your own unit mix, pin or ban enemy types with size caps) and the near-peer difficulty tier.
- Tactic breeding and stock-build evolution (needs the hex solver; the heavy part of G).
- The director cannot counter an element yet: enemies have no resistances in 3D and the weapons are the four hand-made ones, so style keys 4 to 9 are reserved for when packets drive weapons (`GARAGE_EDITOR.md`, "What the flow does not do yet").
- Telemetry is not in the replay header; a replay of a `--learn` run does not carry the plans. `WavePlan` is plain data, so adding it to the header is mechanical.
- Cover-seeking habits (`cover_share` in G) are not measured; needs a sim signal for "player was behind cover".
- Bosses are excluded from plans (the 3D game has none yet).
