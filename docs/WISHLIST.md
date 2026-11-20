# Pixbots-3D wishlist and task queue (consolidated 2026-11-20)

There is no file literally called "wishlist". This queue merges every place a wish lives, so the next session can pick from one list.

**Sources**
- `~/.claude/plans/structured-mixing-brooks.md`: the original CP1-51 checklist (the Godot 3D plan from before the Rust restart; the project it described was lost and never pushed). Cited as **CP#**.
- `PIXBOTS-3D-PLAN.md` / `docs/PLAN.md`: the current master plan, its feature-parity checklist and phases P0-P8. Cited as **PLAN**.
- `docs/CHECKPOINTS.json`, `docs/MILESTONE1.md`, `docs/DESIGN_ARMATURES_MODULES.md`, `docs/EFFECTS_PLAN.md`.
- Pixbots-G `Status.md`, `docs/ROADMAP.md`, `docs/OPEN_QUESTIONS.md` (read only). Cited as **G-Status**, **G-Roadmap**.
- Your messages of 2026-11-20 (play-test feedback and the garage brief). Cited as **ask**.

**Tags**
- `auto` = can be done unattended and checked with tests and screenshots.
- `decide` = needs a taste or design decision from you first.
- `G` = needs a change in the shared Pixbots-G crate (gated on your go, on a branch, with G's full checks).
- Size: S (under an hour), M (a few hours), L (a day or more).

---

## A. Just asked for, in the order I'd do them

| # | Item | Source | Tag | Size | Notes / depends on |
|---|---|---|---|---|---|
| A1 | Garage roll-up / unroll animation (hex slabs roll into the mech, and back) | ask | auto | M | **Done 2026-11-20** (CPU-animated per cell, `review/garage/`). |
| A2 | Garage hex inspector (pick a hex, read tile, rarity, weight) | CP16-17 | auto | M | **Done 2026-11-20** (cursor, raised plate, panel); weight not yet shown. |
| A3 | Primary mech shapes ("Voxelbots": knight, grunt, hulk, titan, skirmisher, brawler, nova) | ask | decide (variants) | L | `shapes.rs`, `docs/VOXELBOTS.md`; every shape must keep the existing mesh invariants. **Variants built 2026-11-20 (7 shapes, tested); awaiting your pick.** |
| A4 | Lego-like (not Lego) look: studs, bevels, saturated palette | ask | decide (variants L1-L3) | M | Per-cube mesh changes; perf check on HD 4000. **Variants built 2026-11-20 (L0-L3); awaiting your pick.** |
| A5 | Game-shop room: drop ceiling with fluorescent panels, shelves, posters, walls at the table edge | ask, PLAN P5 | decide (variants R1-R3) | M | Static mesh in one VBO; fog colour decoupled from `CLEAR`; wall placement from `MapLayout.rects`. **Variants built 2026-11-20 (R1-R6); awaiting your pick.** |
| A6 | Terrain variants (felt, dungeon, gothic ruins, sci-fi, city, FightShovel 1920 dust bowl) | ask, PLAN P5, CP36-39 | decide (variants T1-T7) | M | Visual only; pillar footprints stay fixed so the sim hash is unchanged. **Variants built 2026-11-20 (T1-T7); awaiting your pick.** |
| A7 | Frank (shopkeeper) rework: voice bible, contextual tips, Black Market banter | ask | decide (variants F-A, F-B) | M | `docs/FRANK.md`; G is not edited. **Voices F-A and F-B written; tip engine built; awaiting your pick.** |
| A8 | 3D cinematics in the shop-diorama style | ask, CP46 | decide | L | Needs lowercase and punctuation in the stroke font (S). Pilot scene first. **Pilot built 2026-11-20 (G's scene JSON plays on a 3D shop stage); lowercase glyphs done.** |
| A9 | Tracks as an alternative to legs (wider top or bottom), animated tread surface | ask | decide | M | Build model has only leg slots today; needs a locomotion field per armature. **Design note only: docs/TRACKS.md.** |
| A10 | Heavy-wave perf bench (12 enemies, many shots) | M1 step 6 | auto | S | **Done 2026-11-20**: p95 7-8 ms, `perf/wave12.json`. |
| A11 | Pillars and bots block movement | M1 known gap | auto | M | **Done 2026-11-20**; see `MILESTONE1.md`. |
| A12 | Arms' hit boxes follow the crawl pose | ask | auto | S | Same approach as the leg rig. |

## B. Garage (P1) and UI

| Item | Source | Tag | Size |
|---|---|---|---|
| egui integration (spike: does egui 0.37 build against glow 0.17 / winit 0.30 offline?) | PLAN P1, Cargo pins | auto (spike) | S |
| Hex editor panel: place, move, rotate (E), right-click remove, pan and zoom | CP16 | decide (egui vs custom) | L |
| Simulate Energy Flow, step and timeline scrub, red loop warning | CP17 | needs `pixbots_core` hexgrid_sim wired in | L |
| Packet inspector (zoomed single hex, six faces) | CP17 | auto | M |
| Inventory, config popup (faces, synergy), chips, expansion hexes, overclock | CP18 | auto | L |
| Shop, Black Market, scrap, auto-scrap, paint rack, sponsor popup, codex | CP19 | decide | L |
| Test range (dummy damage log) | CP20 | auto | M |
| Save and load G format v6, autosave, named loadouts, import security (size caps, tile allow-list) | CP21 | auto | M |
| Keys settings page (rebind with conflict detection) | PLAN, P0 todo | auto | S |
| Role chassis table (2 roles), real tile weights and element tint | P1 todo | decide | M |
| Cosmetic layer data model (themes, saved per bot), brush paint tool | P1 todo, CP50 | decide | M |
| Multi-hex module footprints (line-2, line-3, triangle-3, rhombus-4, bar-4, flower-7), rotation, validity | DESIGN_ARMATURES next steps | auto | L |

## C. Framework (the grid drives everything)

| Item | Source | Tag | Size |
|---|---|---|---|
| Wire `pixbots_core` hexgrid_sim; sim parity vs G | CP3 | G | L |
| Build stats in Rust (mounts, shield, actuator, jumpjet, thrusters, mass, accumulators) | CP4 | G | L |
| Packet to shot spec (replace the four hand-made weapons): tax, crit, saturation, chopper, Normal/Shotgun/Radial/Beam/Mortar | CP5, PLAN | G | L |
| Power systems from the grid: shield bubbles, actuator speed, jumpjet and blink, thrusters, shared energy and heat | CP6, G-Status heat (parked) | G / decide | L |
| 10 elements by ratio (RAW, KINETIC, PIERCE; FIRE, EXPLOSION; ICE, LIGHTNING; POISON, VORTEX, VAMPIRIC), emergent combos, procs, statuses | CP7-11, EFFECTS_PLAN | auto after CP5 | L |
| Radiation element (nuclear weapon is a stand-in) | MILESTONE1 out-of-scope | decide | M |
| Auto-equip solver (also used by enemies) | CP12 | G | L |
| Enemies built from real grids (MechLoadoutBuilder, StockBuild, SolverProfile) | CP13 | auto after CP12 | L |
| Mech look from grid, part hitboxes, limb damage | CP14-15 | partly done (cube hit points, structural damage) | M |
| Armour and guards (reactive plating, reflector, weak mirror, stun/shock/freeze guards, anchor, remediation) | CP22 | auto | L |
| Capital weapons (Lance, Missile Rack, Orbiting Array), Magnet, Phase Shifter | CP23 | auto | L |
| Cloak, smoke, jammer | CP24 | auto | M |
| Heal beacon, capture buffs, drones, brands and sponsorships (7 brands) | CP25-27 | auto | L |
| Switched capacitor tiles on 4 hotkey channels; Overload Reactor (Elite Four reward) | G-Status owner ideas | decide | M |

## D. Enemies, AI, bosses (P4+)

| Item | Source | Tag | Size |
|---|---|---|---|
| All roles (scout, brawler, sniper, ambusher, flamethrower, support, jammer, commander, diver, drone) with role chassis | CP28, PLAN | auto | L |
| SquadDirector, squad templates, learning, TacticGenome, PlayerModel, pressure, habits, orders log | CP29, CP31 | auto | L |
| Bot pool, garage-return rebuild, power scaling, rarity unlock waves | CP30 | auto | M |
| Cover, LOS, search, hazard sense in 3D (3D-aware flow field) | CP32 | auto | M |
| Bosses (11 abilities, 6 enrage styles, 5 position styles), dragon-scale and Baneblade-scale, boss LOD, compound hitboxes | CP33, PLAN | decide | L |
| Rivals (15 Regulars, Elite Four, Frank), nemesis, champions, megaboss | CP34 | auto | L |
| Gene pool, style cards, War Room | CP35 | auto | L |

## E. World and run structure (P5)

| Item | Source | Tag | Size |
|---|---|---|---|
| Map types (19) and biomes (10), layouts (7), terrain height; start with 5 | CP36, G-Status new map types (Urban, Hilly, Mountains, Lakelands, Beach, Islands, Caves, Sports arena, Colosseum, Hydrothermal, Swamp, Dense forest, Desert arches) | decide | L |
| Obstacles, destructibles, trees, ~150 set pieces | CP37 | auto | L |
| Weather, biome FX, terrain effects (water, ice, lava), dust | CP38, EFFECTS_PLAN | auto | M |
| Hazards (geyser, lava vent, oil slick, unexploded ordnance, zone objective) | CP39 | auto | M |
| Loot, streak, haul at risk, auto-scrap, extraction | CP40 | auto | M |
| Wave structure: forced garage every 10th wave, boss every 5th, campaign and endless | CP41 | auto | M |
| Non-rectangular and per-table terrain themes | DESIGN_ARMATURES open | decide | M (A5/A6 start this) |
| Night missions (deferred by design) | PLAN | decide | M |

## F. Modes and meta (P6)

Daily run (seeded) and leaderboard stub, Boss Rush, Tournament bracket, Frank's Challenges ("The Eye"), Wager Waves, Bot League, run and champion cards, Corp Perks, difficulty tiers, RP perks, Pilot Skill Tree, Superweapons, Expedition Map, "Shovelfight 1920" Wednesday table, RTS spinoff (CP42-44, G-Status, G-Roadmap). All `decide`. Sizes L.

## G. Presentation

| Item | Source | Tag | Size |
|---|---|---|---|
| Sound: port procedural SfxSynth and ProceduralMusic; per-element SFX; hit feedback in audio | CP48, PLAN, EFFECTS_PLAN (recommends its own phase) | auto | L |
| Per-element projectile looks (flame, crystal, bolt with hop, droplet, needle, blood-drop) beyond the four stand-ins; lensing pass for vortex; bloom | PLAN, EFFECTS_PLAN | auto | L |
| Shield bubbles (design recorded) | MILESTONE1 | auto | M |
| Rust and weathering levels (G's war eras prewar to apocalypse) on bots, terrain and props | PLAN | auto | M |
| Menus (main, pause, settings, renderer pref, FxTier, debug) | CP45 | auto | M |
| Tutorial (first-run teaches the grid) | CP47 | decide | M |
| Minimap, damage paper doll, HUD themes | CP48, PLAN | auto | M |
| Real UI text everywhere (lowercase, punctuation glyphs in the stroke font) | MILESTONE1 gap | auto | S |
| Zoom-lens range readout | DESIGN_ARMATURES open | auto | S |

## H. Platform, net, ship

Gamepad and HOTAS on the abstract action map (PLAN, auto, M); server-authoritative co-op and PvP via `pixbots_net` (P7, L); GodotSteam multiplayer (G-Status, decide); modding phases 3-4, shared gene-pool hosting (G-Status, decide); macOS, Android, iOS ports (G-Status owner ideas, decide); performance pass with enemy cap and LOD, 30-minute soak, fill-rate benchmark (P0 todo, CP49, auto); release presets and launcher (CP51, decide); mission-based mode after wave parity (PLAN, decide).

## I. Open design questions that block items above

1. Garage UI: egui or custom stroke-font widgets? (blocks all of B)
2. Which Lego-like look (L1 studs, L2 plates, L3 clay)? (blocks A4)
3. Which shape archetypes to keep, and how many per role? (blocks A3, D)
4. Frank's voice (F-A mentor or F-B league-night host)? (blocks A7, the tip engine)
5. Tracks: a locomotion field per armature, or a separate body type? (blocks A9)
6. When the shared Rust core grows (packet to shot, stats, solver), which G-side branch and review process? (blocks C)
7. G-side loose ends: open questions 15-17 in `OPEN_QUESTIONS.md` (AdaptiveTick, Field Repair is player-only, guard tuning).

## J. Not on any list yet, but noticed while working

- The two docs (`PIXBOTS-3D-PLAN.md` and `docs/PLAN.md`) are byte-identical copies; keep one.
- `docs/CHECKPOINTS.json` was stale (it still showed P4 as "later"); refreshed 2026-11-20.
- The garage auto-spins 0.004 rad per command, so screenshots capture a slightly advanced angle.
- The workspace builds only with the G checkout beside it (`../../../Pixbots-G/rust_ext/pixbots_core` path dependency).
