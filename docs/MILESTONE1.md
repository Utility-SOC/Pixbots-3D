# Milestone 1: garage -> arena -> waves (a playable game)

Decisions (user, 2026-11-19): exposed-cube destruction as the damage model; enemies are G's stock builds (assassin, gunner, pyro, ranger,
warden) loaded through our pipeline; a run is wave survival on the map with the garage between waves.

## Steps, each with an acceptance check (all tested in `cargo test` unless marked "play")
1. **Bodies and damage (sim).** A bot's cubes are sim data (cell, group, hp, core). Shots sweep against living bots' cubes (torso group
   rotates with the torso, legs group with the legs); a hit damages the first cube; destroyed cubes vanish and expose the ones behind;
   the bot dies when its core cube is destroyed or too little is left. *Accept:* a shot stream aimed at a bot destroys exposed cubes
   first (armour before the reactor behind it); a bot with no hits keeps all cubes; a dead bot stops moving and firing; no friendly fire.
2. **Enemy bots and AI (sim).** Enemies are mechs with a team, a body, muzzles and mobility from their build; a deterministic controller
   closes to a preferred range, strafes, aims at the player and fires when aligned. *Accept:* an enemy approaches, stops at range, shoots
   the player; AI output is a normal `PlayerCommand` (same physics as the player); same seed and inputs give the same hashes.
3. **Rendering many bots.** Each bot instance has its own mesh rebuilt when cubes are destroyed (masked layout), drawn at its pose; hit
   sparks, destruction debris. *Accept (play):* enemies look distinct per build and visibly lose cubes; frame time stays inside budget.
4. **Wave director and run loop.** Waves of rising size from the table edges, a clear-then-garage pause (Tab view; Enter starts the next
   wave), scrap/score, player death and restart; HUD shows wave, enemies left and the player's core integrity. *Accept:* wave N spawns N+1
   or more enemies; clearing it ends the wave; the core's destruction ends the run; restart resets.
5. **Map rectangles.** Maps become a list of table rectangles (an L of two side by side plus one rotated on the end); movement clamps
   to the union; floor, pillars and culling follow. *Accept:* the bot cannot leave the union; shots and pillars work on every table.
6. **Perf gate.** `tools/room.sh` with a full wave on the HD 4000 stays inside the frame budget (p95 <= 33 ms); add a wave bench.

## Out of scope for M1 (later)
Real weapons from the hex framework and elements (radiation etc.), heat, the egui garage editor, sound, bosses, rivals, shop.

## Status (2026-11-19)
- Step 1 bodies and damage: DONE in the sim (cube hit points, shots hit the first living cube, bot death, no friendly fire; 6 body tests + combat tests).
- Step 2 enemy AI: DONE (deterministic controller emitting ordinary commands; closes in, holds range, strafes, aims with noise, fires in bursts; end-to-end test).
- Step 3 rendering: DONE (many bots, per-bot meshes rebuilt as cubes are destroyed, debris and hit sparks, wreck tint).
- Step 4 wave director: DONE in the sim (Ready -> Fighting -> Cleared -> GameOver, scoring, repair, restart) with the garage view between waves, game HUD (integrity bar, wave, enemies, score) and window-title messages.
- Step 5 map rectangles (L shapes): not yet (grid maps work: --tables NxM).
- Step 6 perf: wave 1 with 3 enemies: 307 fps, p95 4.4 ms on the HD 4000 (no vsync); needs a heavy-wave bench (12 enemies, many shots).
- Known gaps: pillars and bots do not block movement yet; no sound; weapons are dummy shots (22 damage per cube hit); no real UI text (status is in the window title); no shield bubbles (design recorded).
- On-screen text (2026-11-19): a stroke font in the HUD (letters, digits via seven-segment) drives the banners (GARAGE / WAVE N CLEARED / CORE DESTROYED, with a prompt) and a controls cheat sheet in the garage screen. Reason: the game opens in the garage until Enter is pressed and the only hint was in the window title ("I don't have control over my mech").
