# Pixbots-3D: Rust-native, MechWarrior-feel, tabletop-restomod game design and build plan

## Context
Pixbots-G (Godot 2D, ~105k lines GDScript + the pure-Rust `pixbots_core`) is a wave-survival mech game built around a hex-grid
energy framework (garage grid -> packets -> weapons/systems). The 3D game must:
- feel like MechWarrior (decoupled torso) but more FPS-ish, with its own robot design language (not BattleTech);
- use the same garage as G, with the hex grid mirrored on the bot you drive and on every enemy;
- carry every G feature (weapons by element ratio, status effects, AI/squads, bosses, rivals, modes, maps, shop, tutorial...);
- be Rust-native, built for speed from the start, running at 30+ fps on this laptop (i5-3340M, HD 4000, OpenGL 4.2 core on Mesa 23.2.1;
  Vulkan here has hung 3x, so OpenGL is the primary path);
- have a server-authoritative sim so co-op/PvP can come later.

On approval, first actions (blocked in plan mode): create `~/pixbots/Pixbots-3D/` (git repo), copy this plan to
`~/pixbots/PIXBOTS-3D-PLAN.md`. Note: my notes show an earlier 3D attempt (CP1-CP5) existed in `~/pixbots/Pixbots-3D` and is gone
(never pushed). Its decisions are reused below (marked *prior*).

## Decisions from the interview
| Area | Decision |
|---|---|
| Loop | Wave survival (as G) first, mission-based added after feature parity |
| Control | Decoupled torso: legs steer/throttle, torso+arms aim independently; snappier than MW (faster turn, accel, crosshair aim) |
| Input | Keyboard+mouse now; input layer built on abstract actions so gamepad/HOTAS drop in later; **every key remappable in a Keys settings page** |
| Multiplayer | Later, but architecture assumes it: server-authoritative fixed-tick sim, render client, single-player = local host |
| Hardware | This laptop, 30+ fps, OpenGL 3.3/4.2 core; MW3-level graphics, brighter, "restomod" (classic look + modern touches: bloom, soft shading, clean HUD) |
| Lighting | Everything under fluorescent light (bright, cool-white, even, flat shadows). Night missions deferred |
| Hex mirror | Every tile is a visible 3D block; layout mirrors garage; destroyed tiles visibly fall off |
| Bot classes | Role silhouette (chassis per role) + build-driven detail on top |
| Code reuse | Rust crate is the shared core (G keeps using it via its gdext bridge); *prior:* nothing weapon/role is hard-coded, all from the hex framework |
| Stack | Thin custom Rust stack on OpenGL: winit + glutin + glow, glam, egui (garage/menus/settings), cpal/kira (audio), own data-oriented ECS-lite |
| Port scope | Grow `pixbots_core` into the full rules engine, each piece parity-tested vs G; G stays the reference and is not frozen |
| Milestone 1 | Garage -> one arena -> one wave |
| Weapon feel | **Zero kickback**. Impact from muzzle flash + light pulse, hit feedback on the target (sparks, flinch/stagger, target-only hitstop), per-element SFX + HUD/crosshair punch, and small camera shake only when YOU take big hits (settings toggle) |
| MW3 aesthetic | HUD layout matters more than cockpit (user plays with cockpit off). Proportions are Pixbots' own (no BattleTech look). Copy MW3 effect feel for: Gauss rifle, PPC, missiles, lasers. Physical projectiles (autocannon-type) use a better modern model, not MW3's |
| Camera | 5 modes (MW3): right-low, left-low, center-behind, first-person with cockpit + HUD, first-person without cockpit. HUD toggleable in any mode |
| Units | *prior:* 1 hex tile = 2 m |

## World / art direction
- **Setting:** a tabletop in a game shop. Skybox = gaming shelves, boxes, dice towers, posters (like G's cinematics). Floor can carry
  printed-mat "ads", a left-out mat, table edge, props (dice, tokens, pencils) as scale cues.
- **Terrain themes (tabletop-style, mapped from G's `MapTypes`/biomes/set pieces):** D&D dungeon (crypt, keep, caves), Warhammer-style
  gothic cathedrals / ruined cities / bunkers, hyper-futuristic sci-fi (G's "Hyper" variants), skyscraper city (Urban/Ecumenopolis).
  Maps are sometimes varied and sometimes fully themed.
- **FightShovel 1920 map:** in-universe 1920s Dust Bowl combat game: ruined barns, farmhouses, dust piles on fences, sparse crops,
  standing and half-buried trees, wind-blown dust (reuses G's sandstorm/erosion ideas).
- **Rust:** pervasive weathering (G's war eras prewar -> apocalypse become rust/chip/scorch levels); rust on bots, terrain and props.
- **Look target:** flat/low-poly with vertex colour + small procedural textures, strong silhouettes, bright cool fluorescent key light,
  baked/blob shadows, bloom and a light-lensing pass; procedural-first (*prior*), no external art dependency.

## Architecture (Rust workspace in `~/pixbots/Pixbots-3D`)
- `pixbots_core` (shared with G): hex grid, tiles, packets, sim, stats, projectile spec, status, AI. **No engine types, no floats-by-RNG
  surprises**: seeded RNG (port of G's `SimRng`), fixed-tick, data in / data out. Today it has 2.4k lines (hexgrid_sim, flight,
  flow_field, broadphase, separation, solid_grid, geometry, hex); the tile rules, `MechGridSim` and `Mech` stats collection live in
  GDScript and get ported here. G's gdext bridge (`rust_ext`) is the existing consumer; `RustGridSimParityCheck` pattern extends to every port.
- `pixbots_sim`: authoritative world (entities as plain arrays/SoA, command queue in, snapshot out, fixed tick e.g. 60 Hz sim / render
  interpolated). Contains movement, torso twist, collision, projectiles, damage, status, AI, waves.
- `pixbots_render`: glow/OpenGL renderer: instanced meshes, GPU-instanced particles, one big dynamic buffer for projectiles/trails,
  lensing/distortion pass (copy of the scene colour sampled in a shader), bloom, HUD via egui + custom quad batches.
- `pixbots_app`: window/input (action map + Keys page), audio (port G's procedural `SfxSynth`/`ProceduralMusic`), camera rig, UI, save I/O.
- `pixbots_net` (later): transport + replication over the command/snapshot boundary. Nothing in sim may touch render or wall-clock time.
- Save compatibility: read/write G's `user://saves` JSON (SAVE_FORMAT_VERSION 6) so the same garage and builds work in both games.
  Tile stats come from the same `tiles/*/stats.json` files.

### Design rules
1. Weapons, shields, actuators etc. come from grid sinks and packets, never from tables (*prior*, user-enforced).
2. Every ported rule gets a parity check against G (same seed, same grid, same output); the G repo is the reference.
3. Sim never reads render state. Render never mutates sim.
4. Budgets are written down before features (see perf loop) and every checkpoint is measured against them.

## Bot design
- **Hex -> 3D (from G's mapping doc):** a naive cube mapping flattens every hex onto one diagonal plane. Fix: each tile is a hex-prism
  column extruded perpendicular to its part plane, depth from tile weight (`HexTile.get_weight()`) with rarity as multiplier, so a
  weapon mount visibly juts out and routing tiles sit flush. Part plane per body slot (TORSO, ARM_L/R, LEG_L/R, HEAD, BACKPACK, DRONE
  keep G's slots). Tile type gets its own block shape (barrel, vent, plate, coil...) and element tint. Mythic tiles get glow.
- **Weapon muzzles/arm aim** come from mount tile positions and the packet capture direction (fixes the capture-direction bug found in 2D).
- **Class chassis table (data-driven, not weapon tables):** sniper (tall, long reach, slow stride), brawler (low, wide, heavy stride),
  flamethrower (stocky, forward-facing tanks), ambusher (low-slung, quiet stride), scout (light, fast, long legs), jammer (antenna crown),
  support (rear equipment, open torso), commander (banner/crest, larger), bosses (scaled-up, ability-specific silhouettes), drones.
  The same chassis table feeds the garage preview so the player sees the same body.
- **Animation:** procedural walk cycle (stride length and bob per chassis), torso twist, jumpjet flare, limb loss from destroyed tiles.

## Camera, controls, HUD
- Camera rig with 5 modes on one key (cycle) plus direct keys; smooth blends; cockpit frame optional; HUD overlay toggle (MW3-style:
  radar/minimap, heat/energy, weapon groups, target readout, damage paper doll from G's status graph, compass, throttle).
- Torso aim from mouse with turn-rate cap, legs follow throttle/strafe steering; crosshair converges on target distance.
- Every action in an `Action` enum with a binding table; Keys page rebinding with conflict detection; saved to settings; gamepad later.

## Weapons and particles in 3D (element ratios drive everything, as in G `Projectile._calculate_stats`)
Move the stat blending into a pure `ProjectileSpec::from_packet()` in `pixbots_core`, then render per element:
- **Kinetic:** real bullets with travel time and optional drop, swept-segment hit tests each tick (not rigid bodies; research shows
  physics bullets miss at speed), tracer lines, impact sparks. Pooled in one instanced buffer. For Gauss: very fast streak + backtrail.
  (Optional deeper research on modern projectile models once Phase 2 starts.)
- **Vortex:** a gravitational distortion sphere (lensing shader) rather than a spiral polyline. As it travels away, debris/light motes
  spiral outward with growing helix radius; it still pulls/pins per G's `VortexEffects`.
- **PPC:** blue energy ball with arcing sparks, brief glow on impact, faint blue afterglow on the hit part (MW3 detail).
- **Lasers/beam:** additive beam with heat shimmer; **missiles:** smoke-trailed, homing, salvo/AOE modes.
- **Fire/Ice/Lightning/Poison/Explosion/Pierce/Vampiric/RAW:** each gets a 3D look (flame particles, crystal, bolt with hop, droplet,
  burst, needle, blood-drop, sphere). Blending: the dominant element sets the core shape, secondaries add particles/orbiters, same
  mixing logic as G (24-sample shape blend becomes per-instance shader params).
- **LOD/saturation:** past ~90 live shots use cheap stand-in visuals (as G does).
- Zero kickback anywhere: no camera, body or weapon recoil. Impact is shown on the target and in HUD/audio.

## Enemies and AI
Port G's role/squad system with the chassis table above: SquadTemplates, SquadTactics (swarm, pincer, hammer_anvil, encircle, bait_flank),
PlayerModel, CoverBrain, HazardSense, TacticGenome, wave director (encounter every 5th wave, rivals every 10th, megaboss 25s,
traveling champions), bosses (11 abilities, 6 enrage styles, 5 position styles), rivals (15 Regulars + Elite Four + Frank). AI runs on the
sim tick with per-frame budget slices; navigation via 3D-aware flow field (extends `flow_field.rs`).

## Feature parity checklist (from the G inventory; each ticked only when parity-checked)
- Elements x10, projectile blending, shield counters, status effects (burning, poisoned, bleeding, scalded, frozen, paralyzed,
  immobilized, staggered, concussed, vortexed, rent, drenched), mines/gravity wells, biome interactions.
- Tiles: all ~40 subclasses incl. Core/Accumulator/Splitter/Reflector/Amplifier/Link/Shield/Jumpjet/Actuator/DroneBay/Cloak, brands (7).
- Garage: grid editor, drag/drop inventory, packet inspector, test range, auto-equip solver, paint rack, sponsorships, shop/Black Market,
  salvage/upgrade/infuse, saves/loadouts.
- Enemies, squads, bosses, rivals, War Room (lineage graphs, export/import, gene pool, style cards), Champion/Run cards.
- Maps: legacy biomes + data-driven map types and Hyper variants, set pieces (~150), destructibles, hazards, weather, eras.
- Modes: Campaign, Endless, Sandbox, Boss Rush, Tournament, Frank's Challenges, Daily Run, Bot League, Wager Waves.
- Meta: difficulty tiers, RP perks, capture buffs, loot/extraction, tutorial + cutscenes, procedural music/SFX, settings, debug room.

## Phases (each ends in checkpoints, a "what to test" card, and a perf gate; the checkpoint board `docs/CHECKPOINTS.json` is kept current per *prior* upkeep rule)
- **P0 Foundation (week 1):** repo + workspace, CI-less local scripts, window + GL context, fixed-tick loop, action map + Keys page skeleton,
  FPS/frame-time overlay, DebugRoom3D harness, bench scripts, perf baseline JSON. Port `SimRng`, `HexCoord`, save loader (G JSON).
- **P1 Garage + bot viewer:** load a G save, egui hex editor, 3D bot preview from the grid (the hex mirror), chassis table first 2 roles.
- **P2 Arena + drive:** flat fluorescent arena, torso/leg control, 5 cameras, HUD, jumpjet, collision. Perf gate.
- **P3 Combat core:** port packet->shot, stats, damage; kinetic + vortex first, then remaining elements; status effects; shields.
- **P4 Enemies + waves:** 2 roles, then all roles; AI port; wave director; Milestone 1 playable (garage -> arena -> one wave).
- **P5 World:** tabletop skybox, terrain themes, FightShovel 1920, hazards, weather, rust/weathering, destructibles.
- **P6 Meta/modes:** shop, bosses, rivals, War Room, modes, tutorial, audio port.
- **P7 Net-ready:** transport, snapshot replication, listen-server, prediction/reconciliation for the local player; co-op test.
- **P8 Polish/perf:** restomod pass, settings, soak tests, optimization sweep.

## Recurring testing and performance loops (built in P0, enforced at every checkpoint)
1. **Unit/parity checks:** `cargo test` in each crate; `parity/` harness runs G (headless Godot) and Rust on identical seeds/grids and diffs
   derived stats, shots and sim output. Adapted from G's `tools/run_checks.sh` (exit status = non-passing count).
2. **DebugRoom3D:** headless-able scene with flags (`--wave --spawn --ring --seconds --warmup --events --report`), prints one
   `ROOM_SUMMARY {json}` line + per-second series (fps, worst frame, entities, projectiles, draw calls, tris, memory).
3. **Timing rule:** wall-clock `Instant`, never delta. **CPU canary:** port G's `norm_fps` (60000-iteration sqrt loop each second,
   re-calibrate the reference on day one) because this laptop throttles at ~93 C and drifts 30-50%.
4. **A/B bench:** `tools/bench_fixed.sh` pattern: interleaved ABBA runs, min-of-N, only trust gains >10%, throwaway data dir per run.
5. **Perf budgets (initial, tune after P0 baseline):** frame <= 33 ms p95 and <= 50 ms worst at full wave; draw calls <= 400;
   tris <= 400k; live projectiles <= 300 (LOD past ~90); sim tick <= 8 ms; no per-frame heap allocation in hot paths; mem steady.
   `perf/baseline.json` is committed; a check fails if a metric regresses beyond tolerance.
6. **Hitch detection:** frame-time ring buffer flags any frame > 50 ms with the last events (flight recorder style, ported from G).
7. **Soak:** 30-40 min garage + arena soak at each phase end (watches memory, GPU, driver hangs; G's soak ran 40 min on OpenGL).
8. **Cadence:** every checkpoint runs checks + DebugRoom3D at 2-3 loads and updates the board; every phase gate runs the soak and a
   profile (perf/flamegraph) before moving on. `--release` + `opt-level=3`, `lto=thin`, `codegen-units=1` for bench builds; dev profile
   `opt-level=1` for playable debug builds. Mind the dual-core compile time (use `cargo check`, workspace split, `mold`/`lld` if available).
9. **Safety:** never launch/kill MW3 or G while the user may be playing; kill only own PIDs; run G with `--audio-driver Dummy`; run Rust game
   silent in tests.

## Reference gathering (after plan approval, since launches change system state)
- Launch Pixbots-G (via `~/Desktop/pixbots-launch.sh --silent`, which also does a `git pull --ff-only`) to study the garage, effects and HUD.
- Launch MechWarrior 3 (user-authorised) for HUD layout, camera modes, mech animation, PPC/Gauss/laser/missile effects. Capture screenshots;
  note fluorescent-light palette targets for the restomod look.
- Browser research: modern physical-projectile models; tabletop terrain/dust-bowl references; retro-restomod shading techniques.

## Verification (how each phase is proven)
- `cargo test --workspace` green; `tools/run_parity.sh` zero diffs; `tools/room.sh --report` shows budgets met; user play-test card per
  checkpoint; garage round trip (build in 3D garage -> save -> load in G and back) at P1; Milestone 1 demo recording at P4.

## Open items (default in bold if the user doesn't say otherwise)
- Whether a lighter tier is wanted for weaker GPUs later (**no, this laptop is the floor**).
- Scale of bots vs "miniatures": **bots are mech-scale, set pieces are scaled terrain, with tabletop props visible at the edges**.
- G repo change for shared core: **do it on a branch, run G's full check suite (287 passing), merge only on user go-ahead**.
- Push to GitHub: **only on explicit go**; new private repo `Utility-SOC/Pixbots-3D` suggested so this loss is not repeated.

## Decisions update 2026-11-19 (after research)
- **Simplified projectiles:** a configured weapon behaves the same every time; energy available only scales magnitude (damage, size, range within caps). The per-shot element-ratio blending from G is dropped for 3D. The weapon's behaviour is fixed when the grid is simulated, so it still comes from the hex framework (no hard-coded weapon tables), but `ProjectileSpec` is computed once per weapon, not per shot.
- **Table and scale:** 8 ft x 4 ft table (2438 x 1219 mm). Mech = a 28 mm figure. Working scale 1 table mm = 0.4 m, so mech ~11 m tall, 1 hex tile = 2 m (matches the earlier decision), arena ~975 x 488 m.
- **Bosses:** dragon scale (an ancient dragon is wingspan ~600 mm on the table = ~240 m, dominating the battlefield) and some Baneblade-scale tanks (~250 mm = ~100 m). Both are rough miniature estimates to confirm. Needs boss LOD, large compound hitboxes and segment sweeps against them.
- World unit: 1 unit = 1 m (the 0.4 factor is only a design conversion to tabletop mm).

## Decisions update 2026-11-19 (P1: cubes and cosmetics)
- **Cubes, not prisms:** each hex tile is one 2 m cube; the hex's six sides are the cube's six faces (`fold_cell`: six 60-degree wedges fold the hex plane onto the cube lattice, injective, tested). Hex rules stay the source of truth (shared with G). Limitation: a hex grid has triangles and a cube lattice does not, so two neighbours of the same tile can touch only along an edge; the energy graph is still the hex graph.
- **Everything touches:** the torso's Link tiles (`target_slot`) mark where each part plugs in; each limb's Energy Intake (head/backpack: Torso Return) tile is the other end. Parts that would overlap slide sideways and gain a short strut of structural cubes. A test on the real loadout asserts no overlaps and one face-connected solid.
- **Limbs hang vertically** (longest axis aligned to world up, attachment end on top). Empty hexes are structural armour cubes with greebling on exposed faces.
- **Cosmetics are a separate layer (future):** players will customise looks like Warhammer greenstuff. Keep appearance data (greeble sets, paint, sculpted add-ons) separate from the rules grid; "sets" carry themes; rules never read cosmetic data. Later: basic sculpt/paint tools. Today's greebling is deterministic procedural and should become a theme-set lookup plus a per-bot saved cosmetic layer.
- **Module looks (done in P1):** each tile type has its own look built from small boxes on the cube's best exposed face (splitter fork, reflector panel, amplifier fins, core glow, actuator piston, link frame, intake funnel...); rarity adds corner trim. Visual only.
- **Open idea (user, undecided):** drones, and maybe every bot, get a base shape (chassis silhouette) that their cubes/hexes then modify. Fits the existing chassis-table plan; decide when role chassis (P1/P4) and drones are designed.
- **Aesthetic rules layer (user idea, to design):** basic design rules for a bot's overall look (symmetry, stance, limb proportions and attach points, palette, greeble density, silhouette per role or theme set), with the build's cubes then added within those rules. Same layer holds the chassis base shape, drone shapes and themed sets; it is data (a "style"), applied by the mesher, never read by the rules engine. Today's mesher hard-codes one standard style (cube fold, vertical limbs, grey armour greebling); the next step is to pull those choices into a `Style` struct so a chassis or set can override them.
- **Open design note (user, 2026-11-19):** the hex grids may need substantial changes and tiles may need rescaling; multi-hex modules should be common, not just weapon mounts (G's Lance is the only 3-cell tile today). To explore: footprint-based tiles in the shared core and the 3D mesher (one module spanning several cubes, with its own silhouette), and revisiting part grid shapes and the 2 m tile scale once the garage editor exists. Not decided; G's grid stays the reference until then.
- **Legs (user, 2026-11-19):** stubby legs are fine, and tracks are an acceptable leg style. Treat locomotion type (legs / tracks / others later) as a field of the style layer: same hex grid, same attach points and ground level, different walk and render.
- **Armatures and multi-hex modules (decided 2026-11-19):** see docs/DESIGN_ARMATURES_MODULES.md. Catalog armatures (shapes, attach points, locomotion, base look), free structural armour for empty hexes with optional upgrades, rotatable multi-hex module footprints as one graph node with cost scaling by cell count.
- **Thermal layer (user idea, 2026-11-19):** a per-part heat pool as its own layer in the 3D addon core, with heat sinks, thermal plating and exhausts as cube modules and Coolant Tap / Exhaust Feed sink tiles in the hex grid; armour and other external effects live on the same surface layer. See docs/DESIGN_ARMATURES_MODULES.md. Overheat behaviour undecided.
