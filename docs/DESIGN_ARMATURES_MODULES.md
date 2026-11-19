# Armatures and multi-hex modules (design, 2026-11-19)

Status: decided in principle by the user (answers below); data model is a proposal to implement in P1/P2. Nothing here changes G's rules until the shared core grows it, and G stays the reference.

## Problem
A bot needs more cubes to look good, but placing one tile per hex is tedious, and a fixed per-part grid (torso 18, arm 10, leg 9, head 3, backpack 9) gives few cubes and little silhouette control.

## Decisions (user)
1. **Armature catalog.** A bot is built on an armature chosen or unlocked from a catalog (shop, rarity, Black Market). An armature defines every part's hex shape, the attach points between parts (the Link / Intake tiles), symmetry, locomotion (legs now, tracks later), and the base look. Enemy roles and drones are armatures too, so each class gets its own silhouette. This replaces today's per-part shape growth with authored (later rule-generated) shapes.
2. **Empty hexes are free structural armour**, and players can upgrade cells later (plating: more health and weight, optional layer). Only modules the player cares about must be placed, so more cells per bot does not mean more clicking.
3. **Multi-hex modules.** A module has a footprint (a set of hex offsets from an anchor) that can be rotated in six directions. It is one node in the energy graph with ports on its boundary cells. Power, mass and cost scale with cell count, so big modules are about convenience and silhouette, not free value.

## What already exists in G (reuse)
- `HexTile.footprint_offsets` (anchor + offsets, assigned at placement), `get_footprint_size()`, `get_footprint_shape()` ("line", cluster for the Orbiting Array), and `HexGridComponent.add_tile/remove_tile/get_all_tiles` dedupe a multi-cell tile into one logical tile.
- Rust sim: `RustGridSim.gd` passes footprint cells and the core does multi-cell capture with per-face bookkeeping. Only the Lance (3-cell line) and Orbiting Array use it today.
- 3D mesher: a tile outside the declared part shape is already drawn; this extends naturally to one module covering several cubes.

## Proposed data model (shared core, serialisable)
```
Armature   { id, name, locomotion, symmetry, style, parts: [PartSpec] }
PartSpec   { slot, cells: [Hex], attach: [AttachPoint{ cell, to_slot }], upgrade_cap }
Module     { id, name, category, footprint: [HexOffset], ports, rarity, cost_curve }
Placement  { module, anchor: Hex, rotation: 0..5 }
Build      { armature: id, placements: [Placement], cell_upgrades: [{part, cell, level}], cosmetics }  // cosmetics separate
```
- G's current seven parts become the "standard" armature, so every existing G save loads (converter: unplaced cells become free armour).
- Footprint library starts small: line-2, line-3, triangle-3, rhombus-4, bar-4, flower-7. Rotation applies the six hex rotations to the offsets. Placement is valid if every cell is free and inside the part's cells.
- Energy graph: a module is one node. Ports are the boundary cells' outward edges (the footprint's interior edges are internal). Multi-cell capture already exists in the Rust sim; generalise it from Lance to any footprint, with a parity check against G for the Lance first.
- Balance: cost, weight and output scale with cell count (start with a mildly sub-linear curve so big modules are not strictly better, then tune with the solver and bench).
- Modules and armour look: each cell of a module is a cube; the module chooses its silhouette (barrel across three cubes, a reactor flower, a plate), so one placement adds several cubes of character.

## Open items
- Part grid shapes may change (user: grids may need substantial rework; tiles may need rescaling). Armatures make that a data change, not a rules change.
- Hex-to-cube fold limitation (triangles) still applies; modules whose footprint contains a triangle fold into an L; check the fold keeps a footprint face-connected.
- Cell upgrades (plating) are a second phase; the first phase only needs free armour.
- Rule-generated armatures (design rules for symmetry, stance, proportions) are later; the catalog format is the target for such a generator.

## Next steps
1. Add `Armature`, `Module`, `Placement` to `pixbots_build` and a converter from G builds to the standard armature.
2. Footprint rotation + placement validity + tests.
3. Mesher: one module = several cubes with its own silhouette; first modules: Weapon Mount line-3, Reactor flower-7, Armour plate triangle-3.
4. Core/Rust sim: generalise the multi-cell capture; parity test against G's Lance.
5. Then the egui garage editor, built against armatures and footprints from the start.

## Layout rules learned from the demo (2026-11-19, user feedback)
- Arms must not touch legs: arms keep one full cube of clearance from every leg cube (struts too), sliding outward if needed. Guarded by a test on the real loadout.
- Stance narrower than shoulders: the leg stance (max |x|) must be smaller than the shoulder width. Stated as a style rule (`stance_width < shoulder_width`); tracks are a narrower, tighter locomotion style later.
- Articulated wrists: each arm ends in a hand (its lowest row). Today the hand hangs 0.5 m lower with a dark joint block and pins in the gap. Next: make arms and hands separate rigid groups so the hand aims independently of the arm (P2 animation), with the joint as the pivot.

## Volumetric modules (user idea, 2026-11-19; interpretation to confirm)
- A reactor (and other large modules) may be a true 3D block, e.g. 3x3x3 = 27 cubes (the user wrote "27 cubes (9x9x9)"; read as 3x3x3), not a flat hex footprint. It is still ONE node in the energy graph; the hex rules layer sees one module with ports on its surface, and the 3D layer sees a volume.
- The torso must expand around a big module so it does not eat the whole torso: an armature's part shape is not fixed when a module needs room. Options to design: (a) the armature declares a reactor bay (a reserved volume), (b) the part shape grows by the module's cell count plus a shell, (c) bigger modules require a bigger armature tier. Prefer (a)+(c): each armature has bays of defined size; bigger armatures have bigger bays.
- Consequence for the model: a `Module` footprint becomes either hex offsets (flat, rotatable by 60 degrees) or a cube volume (3D, rotatable by the 24 cube rotations); both map to cells in the part's cube lattice. Armour fill and the shell around a bay are free armour, as before.
- Volumetric modules also change cost scaling: cost by cell count still applies (27 cells ~ 14x base on the current curve), so balance stays a data question.
- **Reactor size tiers (user):** basic/common reactors are 1x1x1 (1 cube), small low-level ones 2x2x2 (8 cubes), large ones 3x3x3 (27 cubes). Tier sets the volume; the torso/armature bay and the shell around it scale with it, so a big reactor never eats the whole torso.

## Hitboxes from exposed cubes (user idea, 2026-11-19)
- Today G's mechs use simple collision shapes. With cube bots the hittable surface is the set of EXPOSED cubes (faces with no neighbour). Buried cubes are protected by the cubes around them; destroying an outer cube exposes the one behind it. So armour fill, greebling and module placement matter in combat: a reactor deep in a torso is safe until the armour shell is breached.
- Design to prototype: per-cube hit points (armour cubes cheap, modules costly), segment-vs-cube sweep for projectiles against the bot's occupancy grid (a small voxel DDA per bot, reusing the projectile sweep), destruction removes the cube and re-exposes neighbours (and can detach limbs connected only through the destroyed cube, matching "destroyed tiles visibly fall off").
- Netcode: the occupancy grid and cube HP are sim state per bot (deterministic, compact); the client mesh rebuild uses the same data. Broadphase: one AABB per bot first, then the voxel walk.

## Influences: the game is a love letter to mecha (user, 2026-11-19)
Armored Core (modular parts, boosters), BattleTech (heavy 'Mechs, torso twist), Gundam and Zaku (broad chest, pauldrons, small head), Code Geass knightmare frames (slimmer frames, wheeled/landspinner movement), Shogo (anime-FPS), Star Wars AT-AT walkers and their ilk (quad walkers). Design consequences:
- The armature catalog should span traditions, not one body plan: heroic biped (broad chest, high shoulders, small head), heavy biped, quad walker (AT-AT: four legs, slung body, head at the front), tracked tank-mech, wheeled/hover frame (knightmare), light skirmisher, drone. Locomotion and proportions are armature data.
- Style rules express the look: chest bulk, shoulder height, waist, head size and fins, pauldron size, stance width, hip height. The current standard style is the "heroic biped": high shoulders, broad chest, narrower waist, pelvis, chunky leg blocks.
- Reference study is welcome (the user is open to browsing Gundam/Zaku/AT-AT shapes for bulk and silhouette); original shapes only, no copied designs.

## Thermal layer and surface effects (user idea, 2026-11-19)
Heat is a layer of its own in the 3D addon core; the hex energy grid and G's tile rules are not changed.
- **Model (decided):** a per-part heat pool (each body part has one heat value and a cooling rate). Not per-cube diffusion. Optional light hook: a cooling module's dissipation is scaled by how much of it is exposed (count of its exposed cube faces), so placement matters a little without simulating conduction.
- **Inputs (from the energy sim, read-only):** heat from shots fired (by weapon magnitude, hotter for fire), energy flowing through conduits and reactors (small loss as heat), and thermal modules' own state. **Outputs:** fire-rate / cooldown scaling, movement scaling, damage resistance, effects (glow, exhaust trails).
- **New modules (cube side, no grid rule changes):** heat sink, thermal plating, thermal exhaust. They are ordinary modules with footprints (single or multi-cube) placed on the bot; exposed surfaces count for cooling.
- **Hex grid hooks (new sink tiles only):** a Coolant Tap / Exhaust Feed tile that is a sink in the hex graph, so players route packets toward the cooling system. Packet effects: Ice packets make cooling more efficient; Fire packets empower an exhaust (fire trails, a flamethrower-like vent); other elements can later modify the thermal layer (e.g. Vortex pulling heat, Lightning arcing it). Tile rules in G stay untouched; these are 3D-addon tile types.
- **Surface / external effects layer (general):** armour is the same layer: plating cubes carry material properties (HP, resistances, heat capacity, ablative or reactive behaviour). Thermal plating is armour that trades protection for cooling. Hit logic reads exposed cubes (see hitboxes), cooling reads exposed faces, visuals read both (hot cubes glow, vents emit).
- **Open:** what overheating does (gradual fire-rate and speed penalties, MechWarrior-style shutdown, damage to hot parts, heat as a resource for hot-powered modules); the user selected none yet. Default to gradual penalties until decided. HUD: per-part heat on the paper doll.
- **Code shape:** `pixbots3d_core::thermal` (pure state: pools, rates, scaling curves, tests) fed by sim events; renderer reads a snapshot for glow/exhaust; netcode replicates the per-part heat numbers (a handful of floats per bot).

## Weight vs torso capacity (user, 2026-11-19) - implemented as `pixbots3d_core::mobility`
- A bot's mass (total cubes, armour fill and struts included) is compared with its torso's capacity (`10 x torso hexes x (1 + 0.5 x rarity)`, placeholder). load = mass / capacity. At or under 1: full agility. Over 1: turn rate falls hardest, then acceleration, then top speed (`1 / (1 + k (load - 1))` with k = 0.9, 0.7, 0.45, floor 0.25).
- The sim applies per-bot `Mobility` scales to turn, acceleration and speed; the default G loadout has load 1.01 (no change in feel). A very heavy build on a small or low-rarity torso turns slowly: the cost of going big. The capacity curve and weights (module mass, not just cube count) are to be tuned with the bench and play-testing.
- Later: legs get walk animation (at different proportions, when they are legs and not tracks); arms and hands become separate aiming parts so wrists pivot (freecam F1 is there to inspect that).
- **Torso pivot feel (implemented, sim):** the mouse moves an aim point; the torso chases it with limited angular acceleration (16 rad/s^2) and a top rate (3.2 rad/s), both scaled by the bot's mobility, braking early so it never overshoots; the aim may lead the torso by at most 1.5 rad (a twist limit). Heavy bots lag more. Next: draw the aim marker (MechWarrior's arm-vs-torso reticle with a line between them) so the lead is visible.
- **Controls and HUD (implemented, user 2026-11-19):** K cycles the five camera views (center behind, right low, left low, first person with cockpit, first person without); H toggles the HUD (reticle; the cockpit frame belongs to its camera view); T toggles torso lock (torso follows the legs, mouse ignored, A/D turn and Q/E strafe: tank layout); F1 free camera; [ ] mouse sensitivity. Reticle: amber aim ring plus cyan torso marker, a thin line between them; the ring zooms in (contracts) as the torso converges on the aim. Range-based zoom with real targets comes with combat; exact MechWarrior 3 reticle behaviour still to be captured from the game.
- **In-situ zoom (implemented, user 2026-11-19):** MechWarrior-style, not a Borderlands whole-screen scope and not a corner window. Hold the right mouse button: a framed lens opens right over the aim point and shows a magnified view (16 degree FOV, about 4x) of what is under the reticle, from the main camera, while the rest of the screen is unchanged; it has its own crosshair. It is a second scene pass into a scissored viewport (about one extra scene draw while held, so it counts against the perf budget). Mouse sensitivity drops 40% while it is up. Later: range readout and target info in the lens.
- **Vertical aim (implemented):** the mouse also moves a pitch aim point (limits -0.45 to +0.70 rad) and the torso tilts after it with the same weight as yaw; first person looks along the torso's pitch; the reticle, torso marker and zoom lens follow it.
- **HUD colour (implemented, user 2026-11-19):** amber (default) or green phosphor; `C` cycles it in game, `--hud green|amber` sets the start. All HUD lines are hairline weight. Later: persist in settings, more themes, per-element accent colours.
- **Engine-power throttle (implemented, user 2026-11-19):** W/S move a persistent lever (0.7 per second, reverse to -40%) and the bot holds that speed with no key held; X is all stop; R toggles back to direct throttle (hold W/S). Authoritative in the sim (`MechState.lever`, `BTN_CRUISE`). HUD: a hairline gauge (bottom left) with the setting as a filled bar from the zero line, a cyan tick for actual speed, and seven-segment numbers: engine power percent beside the mark, speed in km/h under it.
- **Cockpit canopy (user 2026-11-19):** the head front is a BattleTech-style canopy (Bushwacker / Daishi / Supernova / Menshen cues): armoured brow, framed glass panes with mullions, cheek posts, sensor lens, chin plate with vents; not a painted face. Cockpit location is to become armature data (head or chest); K now exits free camera and garage view and selects a drive view.
- **Free cursor aim (implemented, user 2026-11-19):** the reticle is locked to the mouse across most of the screen (about +-42% wide, +-38% tall). The client turns the cursor into a world ray (last frame's camera), and sends the yaw offset from the torso heading and the absolute pitch (`BTN_CURSOR`); the torso chases that aim with weight, so the further the cursor is from the centre, the harder and longer it turns; centre the cursor to stop. V toggles back to the earlier aim-point mode. The zoom lens opens at the cursor and magnifies along its ray.
- **Dummy shots (implemented, user 2026-11-19):** left mouse or Space fires volleys (0.16 s apart) from the bot's real weapon mounts (barrel tips computed from the layout), converging on the aim point at 150 m. Sim: fixed pool (512), 320 m/s, swept-segment hits against the ground and the pillars (no tunneling), impact events. Zero kickback by rule: firing never moves the shooter (tested). Visuals (cosmetic client state): stretched unlit tracers, muzzle flashes, impact flash + sparks. No audio yet.
- **Radiation synergy (user idea, 2026-11-19):** radiation becomes another synergy (element) in the 3D addon, beyond G's ten. Radiation projectiles look like tiny bombs and leave tiny mushroom clouds on impact (stem + cap particles, glow), subject to the mixing rules of the other synergies when combined (e.g. fire+radiation, ice+radiation to be designed). Needs: an element enum in `pixbots3d_core` extending G's synergy vector, projectile visuals per element, and impact-effect variants (mushroom cloud) alongside the dummy spark effect.
- **Aim modes (revised, user 2026-11-19):** the joystick-style free cursor spun the torso for as long as the cursor was off centre ("bonkers"), so the default is the world-locked aim point again (the mouse moves an aim point instantly, the torso catches up, the reticle slides back to centre), with the reticle's reach widened to about 46 degrees of lead (nearly the screen edges). Joystick cursor stays on V for experiments (needs a lower rate cap and a deadzone before it could be a default).
- **Debug capture tooling:** `--shot FILE` (offscreen), `--burst N --span M` (N frames across M consecutive frames, written FILE_0.. and combined with ImageMagick `montage`), `--free yaw,pitch,dist` (start in the free camera), `--aim-pitch R`, `--fire`, `--zoomed`, `--cam N`, `--hud`. Found with it: after drawing the bot, its part mesh stayed bound, so tracers, flashes and sparks drew with the wrong geometry ("shots from the sky"); the renderer now rebinds the unit cube before effects.
- **Convergence at any range (implemented, user 2026-11-19):** shots converge where the aim ray hits something (ground, pillars; enemies later), so the reticle shows where they land at every distance. The sim computes `MechState.aim_range` each tick (ray from the chest along the aim, clamped to 25..900 m); the reticle and zoom lens sit at that point. Closer than 25 m the barrels would have to cross, so they converge at 25 m (the exception you allowed); with nothing hit they converge at 900 m, beyond shot range (2.2 s at 320 m/s = 704 m), so the left and right streams never cross. Tested: impacts land together on the aimed point, streams keep their order flying at the sky, and the 25 m minimum holds.
