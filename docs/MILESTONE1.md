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
- Step 5 map rectangles: DONE (2026-11-20). `MapLayout` is a list of `TableRect`s (centre, half sizes, yaw) in `pixbots_sim/src/map.rs`; movement clamps to the union and slides along edges, one shared pillar lattice covers every table, enemies spawn on any table (by area) facing the player, the renderer draws each rectangle. `--map l` = two tables side by side plus one turned onto the +x end; `--tables NxM` still works. Tests: 5 in map.rs, plus L driving and L spawning in world.rs.
- Demo tuning (2026-11-20): one enemy per wave by default (`--enemies N`, `0` = growing waves). The player carries `WeaponSpec::DEMO` (60 damage every 0.14 s, about 3x the base 22 damage every 0.16 s that enemies keep); `WeaponSpec` is per bot in the sim.
- Step 6 perf: DONE for the heavy wave (2026-11-20): 12 enemies and constant player fire hold p95 7.1 ms (mat) and 8.4 ms (city, shop room) against the 33 ms budget; numbers in `perf/wave12.json`. One 58 ms hitch at wave start (12 enemy meshes built the frame they spawn): a candidate for pre-building meshes in the garage. Earlier: wave 1 with 3 enemies: 307 fps, p95 4.4 ms on the HD 4000 (no vsync); needs a heavy-wave bench (12 enemies, many shots).
- Known gaps: pillars and bots do not block movement yet; no sound; weapons are dummy shots (22 damage per cube hit); no real UI text (status is in the window title); no shield bubbles (design recorded).
- On-screen text (2026-11-19): a stroke font in the HUD (letters, digits via seven-segment) drives the banners (GARAGE / WAVE N CLEARED / CORE DESTROYED, with a prompt) and a controls cheat sheet in the garage screen. Reason: the game opens in the garage until Enter is pressed and the only hint was in the window title ("I don't have control over my mech").
- Feel pass (2026-11-20): the reticle is drawn at a fixed 400 m along the aim direction (it no longer jumps with the range of what the aim ray hits; shots still converge on the hit); top speed 18 -> 28 m/s; legs are shaped (shank stretched by `leg_stretch` rows, thigh row and foot row filled out with a toe, no box fill) and articulated (hip, knee, ankle hinges, walk cycle driven by distance travelled, `pixbots_app/src/gait.rs`). Animation is cosmetic: the sim's hit cubes stay at rest.
- Later (user, 2026-11-20): tracks as an alternative to legs (wider at top or bottom), with an animated scrolling tread surface. The build model only has leg slots today.
- Feel pass 2 (2026-11-20): aim rays start at the camera (`PlayerCommand.eye`, cm offset from the bot), so the reticle is a fixed screen point and the shots converge exactly under it (reticle-at-fixed-range was wrong: it made shots land below it); strafe capped at 50% and reverse at 40% of top speed, diagonals capped at top speed; a toppled torso lies on its own underside (the drop used the lowest arm cube, which left it hovering) and crawls with a slow short cycle (arms reach and pull, body rocks); the sim owns the walk cycle (`pixbots_sim/src/gait.rs`) and leg hit boxes are swept at the swung pose (`BodySpec.rig`, `Body::sweep_leg`); weapons 1-4 (`pixbots_sim/src/weapons.rs`): kinetic, vortex (standing field that pulls and chews), explosive (24 m blast), nuclear (150 m blast, 6 s reload, slow warhead). Arms do not swing their hit boxes while crawling (cosmetic only).
- Collision (2026-11-20): pillars and bots now block movement (`MECH_RADIUS` 5 m: a bot is pushed out of a pillar's footprint grown by its radius along the shallower axis, so it slides; bots separate when closer than two radii; a bot above a pillar's top is not blocked). The enemy AI weaves slowly (a few seconds each way) while closing in or backing off so it slides off a pillar it is pushing against; a test puts a pillar dead between an enemy and a standing player and checks the enemy still closes to its range. Wrecks do not block. Arms and torso rotation do not collide, only the body's circle. While a bot crawls, its arms' hit boxes now swing with the drawn arms (`ArmRig`, same approach as the leg rig; a test probes the swung fingertip).
- Perf baseline re-set (2026-11-20, `tools/perf_gate.py 0 --update`): the sim hash changed on purpose (weapon, gait phase, house rule and standing vortices are now hashed) and the 64-bot synthetic bench went from 0.0136 to about 0.045 ms per tick (pillar collision, O(n^2) bot separation, gait, four weapons). That is under 0.3% of a 16.7 ms tick; a real wave has at most 13 bots. If the bench ever matters, a pillar broadphase (grid lookup) is the first fix.
