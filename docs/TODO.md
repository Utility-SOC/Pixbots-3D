# Pending work (composed 2026-11-22, after Mythic mount patterns)

Nothing here is lost: the older queues are `ROADMAP.md` (order), `WISHLIST.md` (the long list) and `HANDOFF.md` (state). This page is the live list, newest thinking first. `[you]` = needs a decision or a playtest from you.

## 0. Housekeeping and unverified things (do first)
- [x] Full `tools/validate.sh` run 2026-11-23 (0 failed) after the zones work.
- [ ] **Pixbots-G nuclear edits are uncommitted** in the G repo `[you]` (commit locally? never pushed).
- [ ] Mortar ring drawn but not yet seen in a screenshot; the beam and shotgun have no tracer look of their own.
- [ ] `--lineup shots` image not re-viewed after the nuclear model was added.
- [ ] `[you]` Playtest feel: starter build in packet mode, weapon range 704 m (changes a sim constant and the perf hash), drone damage and reach, `DRONE_DAMAGE_SCALE` 0.5, the new keys (B drone field, U/J auto-fill, N pattern, M aim).
- [ ] **Design question `[you]`**: a shot's damage was capped at 1500 (now 50,000, decided 2026-11-22) and heavier shots fire slower, so amplifier chains past about 500 energy at a mount are worth nothing. Raise or reshape the cap if long routes should keep paying.

## 0b. Decided from the research report (2026-11-23, in the order you approved)
- [x] **Garage step/scrub timeline** done 2026-11-23: `.` steps forward (the first press starts it on the part under the cursor, else the torso), `,` back, `/` off; packets' hexes light in their element, crossed hexes dim, the inspector counts crossings so far; any edit ends it. Needed one small additive edit to Pixbots-G (`hexgrid_sim::simulate_traced`; `simulate` unchanged), committed locally in G, not pushed.
- [x] **Share codes** for builds, first version 2026-11-23 (`docs/SHARE.md`). Open: copy/paste inside the garage, AI profile codes.
- [~] **Delta tooltips**: done 2026-11-23 (hover a tile: what lifting it does to the weapons' energy; hover an empty hex: what placing the selected tile does; real simulator, cached). Still to do: a swap delta (replace with the selected tile), damage per second not just energy, and the test dummy.
- [ ] **Opt-in difficulty modifiers** (Hades-Pact style: toggles, clear level N to unlock N+1, progress per chassis, cosmetic-only prestige). Named **"Masochism"** (not heat: that word belongs to the heat layer).
- [x] **Destruction budget** audit done 2026-11-23 (`docs/DESTRUCTION.md`): support rule, split and debris cap already existed; kill cost fixed (647 ms to 6 ms on a 3072-cube body). Terrain budget (scalable, `--terrain-budget`) added the same day. Open: pick the budget from the calibration run, per-collapse limits, a full-world nuke stress test.
- [x] Mythic cores and microcores divide their power across 1-5 faces with a x2 throughput bonus (2026-11-23; lower rarities unchanged).
- [ ] **Telegraphed special waves** (a visible tell before each).
- [ ] **Co-op built on a once-per-second state hash** (with LAN).
- [ ] **Cosmetics outside the stats and the hash** (decals, trophy shelf, photo mode on top of paint and kits).
- [ ] **Three-state drone orders** (follow, guard, attack).
- [ ] **The kid chooses their first bot** (the start-of-game pick; ties to the corp chassis looks).
- [ ] **Varied part grids as bot aesthetics** (your note 2026-11-23): a part's hex shape and size vary by rarity and by individual part (a Mythic head is bigger than a basic one and can be bizarre, long and spidery like some dropped components): a variety layer above fairings and body kits. Needs a catalogue or generator of grid shapes per slot and rarity (loot parts and enemies); the chassis placement and mesh must follow any shape (auto-fill already handles any hex set). Enemies use it too.
- [x] **Real enemy grids** (first version, 2026-11-23): the five demo grids rebuilt by the auto-fill with a stock by wave band (`enemygen`). Still to do: generated, varied grids (not only G's five; see the varied-grids item above), per-role stock, shields/armour, `[you]` tune the curve by playing.

- [~] **Mix and match across bots** (the original Pixbots goal, revived; from your 2026-11-23 note): single-part share codes (`PXP1-`) DONE 2026-11-23 (`--graft`, `.parts.txt`); still to do: a parts library that drops a saved part into any bot's slot, whole-part loot, varied shapes. See `docs/INFLUENCES_AND_AAA.md`.
- [ ] **From Miner Gun Builder** (guide read 2026-11-23): splitters; count-based tile bonuses (a perk per number of one tile type); a risk/reward tile; a money tile on the route; projectile-count and area shapes as placed pieces; a steep price ladder.

## 0d. Porting G's missing features (plan approved 2026-11-23; capture points first)
- [x] **Capture rings and buffs (phase 3, first)**: `zones.rs` (rings from wave 2: 1, two from wave 10, three from wave 25; hold 8 s; buff by table quadrant: weapons +12%, damage taken -10%, speed +12%, regen 1%/s; 45 s, at most 3, same kind renews), ring and beam drawn in the world, buff chips and a capture bar on the HUD, `--no-zones`, `--start-wave N`. Player only: enemies do not capture yet (needs squads).
- [x] **Wave perf scenario** (`--sim-bench --bench-wave`, its own baseline in `perf/baseline.json`): the old bench never starts a wave, so it could not see the cost of anything the director runs.
- [x] **HUD pack, first part** (2026-11-23): damage paper doll (left, one box per region, green/amber/red/grey) and minimap (top right: enemies, you, capture rings). Still to do: tile-kind dots on the doll, terrain on the minimap, the lives readout (with phase 2).
- [x] **Lives and reboot (phase 2, first part)** (2026-11-23): lives = the difficulty's extra lives + 1 (Medium 3), a destroyed core reboots after 3 s at the wave-1 spawn point with the body repaired, the wave carries on; the last life ends the run. HUD: `LIVES n` and a reboot countdown. Off in the sim benches/tests unless `set_lives_enabled`. Open: a short grace shield after reboot, limb reboot timers, extraction waves.
- [x] **Extraction waves (phase 2, second part)** (2026-11-23): waves 3, 7, 11, 15, ... are extraction waves: 45 s countdown, then a green ring and beam appear at least 90 m away; reaching it clears the wave (killing everything still does too). HUD: countdown, distance, an arrow or chevron, a ring on the minimap. `extraction.rs`, hashed only while active; `--extract-in SECONDS` for screenshots. Open: enemies keep spawning during the countdown (not yet), banking loot like G's haul, the marker choosing a safe spot (terrain), the offscreen arrow not yet seen in a screenshot.
- [x] **Reboot grace and limb reboot** (2026-11-23): 2 s of no damage after a core reboot; a destroyed arm or leg comes back whole after 20 s (never the torso or head); on with lives only (`Body::repair_region`). Open: no visual for the shield or the limb countdown on the doll.
- [x] **Status effects (phase 4, first part)** (2026-11-23): `status.rs`: a packet shot's dominant element starts a status on the bot it hits: fire burns (5 to 25+ /s by shot size, 3 s), poison (4+ /s, 7 s, -20% speed), ice (-60% speed, 2.5 s), lightning (stops the bot 0.4 s, then 3 s immune). Damage over time lands at 10 Hz on a seeded-by-tick cube. Player chips on the HUD. On in the game, off in benches, hashed only while running. Open: statuses from blasts, vortices and hazards; Shock/Freeze/Stun Guards and Status Resist tiles; enemy-side visuals (flames, frost, sparks); never seen on the player in a real run yet; vampiric, bleed, scald, concussed, staggered and rent not ported.
- [x] **Status guards (phase 5, first tiles)** (2026-11-23): Freeze Guard cuts ice time, Shock/Stun Guard cut lightning lock time, Status Resist cuts burn and poison (time and damage) and half as much of the others; strength = the energy the flow carries into the tile (half at 40) up to a rarity ceiling (40% common to 90% mythic); several stack as independent chances. `guards.rs` in the build crate, `Resists` in the sim. Open: a garage tooltip line showing the cut, the rest of the phase-5 tiles (Heal Beacon, shields, Magnet, Phase Shifter, cloak, jammer, Lance, Orbiting Array, Reverse Accumulator, Resonator).
- [x] **Heal Beacon (phase 5)** (2026-11-23): press Z (rebindable) to pulse: mends a share of the whole body, `0.5 x p/(p+60)` with p = G's pulse power (energy into the tile x (1 + 0.5 rarity) x 0.1); cooldown 5 s less 0.7 s per rarity step, floor 2 s (G's). HUD chip "HEAL READY  Z" / a recharge bar. Open: it does not heal drones yet (G's does), Mythic Field Repair (revive limbs, restore tiles) not ported, no pulse ring or sound.
- [x] **Shield Generator (phase 5)** (2026-11-23): a pool of `p/(p+400)` of the body's hit points (p = energy x rarity mult [1.1..10] x 2, G's formula), soaks hits after armour, refills over 8 s after 3 quiet seconds, whole at each wave start and reboot; thin blue bar under the integrity bar. Open: Mythic Aegis/Deflector modes, Reactive Plating, a shield bubble drawn on the bot, a hit flash, damage over time bypasses the shield (burn and poison go straight to the body, as a design choice to revisit).
- [x] **Magnet (phase 5)** (2026-11-23): loot within the pickup radius plus `160 x p/(p+300)` m (p = energy into the tile) drifts to the bot at 70 m/s and is collected on arrival. Open: Mythic filter-by-rarity and the repel (shot-reflecting) mode; no visual field.
- [x] **Cloak Generator (phase 5)** (2026-11-23): key B toggles it (rebindable). Charge lasts G's 2.5/3.5/4.5/6/8 s by rarity (+ up to 50% from energy), drains while on, refills in 10 s after a 2 s pause; enemies only notice the bot within 30 m while it is on; firing, a hit or a second press ends it, and the quarter second after does 2.5x damage (G's ambush). HUD chip. Open: the bot is not drawn translucent, no allies to share a field with, Jammer Module and Smoke Grenade still missing, Keeneye sensors that counter cloaks not ported, enemies do not search for a lost target.
- [x] **Jammer Module, vision mode (phase 5)** (2026-11-23): a field round the bot, 60 m plus up to 160 m by the energy fed in, in which enemies' aim error is multiplied by up to 7 (worst at the centre). Always on. Open: no ring drawn, G's synergy-mute pulse mode and its button, enemy jammer bots, missile jamming, the broadcast of the jammer's rough position.
- [x] **Ground vents (phase 6, first hazards)** (2026-11-23): `vents.rs`: lava vents and geysers from wave 5 (one; two from 15, three from 30), warn (1.2 s / 1.6 s ring) then erupt every 6-14 s (G's numbers); every living bot in the circle loses a share of its hit points (lava 5%, geyser 2.5%) and is set alight or scalded (new Scald status: 5/s, -10% speed, 4 s); hurts enemies too. Ring/column in the world, dots on the minimap, `--vent-in SECONDS`. On in the game, hashed only while present. Open: oil slick, unexploded ordnance, mine emitter, mortar shell, elemental puddle, jumpjet residue, pulse ring; explosions setting vents off early; enemies stepping away from a warning (needs the AI talk); trees igniting; drench (geyser makes lightning hurt more).
- [x] **Wave bench widened** (2026-11-23): `--sim-bench --bench-wave` now also runs statuses, vents and extraction (as well as zones and lives); its baseline hash moved 69d775e3123886a7 -> 1a6add6b5d30530d on purpose, tick cost unchanged (~0.026 ms). The default bench hash 9d0b1a6bfe5fcda5 is unchanged. Shield, heal, cloak, jammer and magnet are not in the bench (no player commands drive them).
- [x] **Oil slicks and unexploded ordnance (phase 6)** (2026-11-23): `ground.rs`. Slicks from wave 6 (1, +1 per 10 waves, max 3): a fire shot within 48 m lights one; it burns 6 s hurting (1% of body hit points per half second) and igniting whoever stands in it, then cools for 4 s. Shells from wave 8 (1, +1 per 8 waves, max 4): a bot within 26 m or any explosion nearby lights the fuse (0.35 s); the blast (110 m) takes 20% of body hit points at the centre, 8% at the edge, and lights neighbouring shells. Hurts enemies too (and counts as a kill). Drawn in the world; wave bench widened again (its baseline hash is now 337ea9b33d8f7483, on purpose). Open: mine emitter, mortar shell, elemental puddle, jumpjet residue, pulse ring; shells breaking terrain; enemies avoiding them (AI talk).
- [ ] Next: and extraction, status effects, tiles, hazards, enemy AI, garage tools, menus. See the plan.

## 0c. Flat garage screen and the testbed (2026-11-23)
- [x] **Flat garage screen (default)**, modelled on G's: part tabs, the part's hex grid large over the turning 3D bot, an action bar, the haul column on the right, a hover tooltip. Click a tab, a haul row, a button or a hex; Q/E change tab; ` (backquote) swaps to the plates in the world (`--garage-3d` starts there). Scenery is also left out of the 3D plates view. `flat.rs` (layout and hit tests, tested).
- [ ] Next for it `[you]`: a bigger 3D bot behind the grid, scroll/zoom and pan, a search/sort/filter on the haul list, Sell buttons, Auto-Upgrade, Clear Grid, a Test Range button, a timeline slider, Builds/Parts browser (the part codes), drag a tile from the list onto the grid.
- [~] **From the G tour (items 1-5 DONE 2026-11-23: icons, path arrows, face popup, search/sort/filter, drag and drop; Sell buttons wait for a scrap currency) (2026-11-23, your notes + shots in the scratchpad `tour/`)**: (1) dark hexes with a yellow glyph icon per tile type instead of text, rarity/selection as a coloured border (green = picked, blue = hovered/linked); (2) yellow flow lines with arrows between hexes ("Show Static Paths" toggle), the path drawn even when no packets move; (3) the face popup with the six directions (E, SE, SW, W, NW, NE) instead of keys 1-6; (4) haul search box (filters as you type), a type filter ("All"), sort (name, rarity ...), rows reading "Splitter / Uncommon (x1.15) [2]"; (5) drag a tile from the haul onto a hex, and between hexes; (6) Sell Common / <= Uncommon / <= Rare buttons.
- [x] **New default build `testbed`** (`config/builds/testbed.json`, made by `crates/pixbots_build/examples/gen_testbed.rs`): every part and tile Mythic, routes by the auto-fill, every spare hex a Mythic strut (142,560 energy to weapons, shots at the 50,000 cap). `--build starter` is the old plain one.

## 1. Garage and energy (the soul of the game)
- [x] Rebuild-from-scratch mode (G/H, `autofill::rebuild`) done 2026-11-22.
- [ ] Auto-fill next: use rebuild for enemy builds (stock set by wave), splitters (one packet to several mounts), catalysts and filters, an element picker so infusers join routes, use it for enemy builds and the starter.
- [ ] Mythic options still to port: **firing quanta** (frames batched into a burst, with Accumulators), **Missile Rack** Mythic modes (hunter or AOE, target preference, extra stored packets for more AoE or damage or seeking), Mythic Drone Bay (class is already pickable at every rarity), patterns on a drone's own mounts (ignored now).
- [ ] G's critical hits, chopper splits, saturation consolidation, accumulator banking, jamming and ambush multipliers (`shots.rs` "not ported").
- [ ] Tile levels, chips, expansion hexes, overclock (need Scrap); clicking hex edges for faces; whole-component placement and loot parts; multi-hex module footprints.
- [ ] Garage UI polish: an on-screen tile palette and paint rack instead of keys, a config popup, packet inspector, hover help (the key list is getting long: B U J N M P O I Y K L).
- [ ] Armour and guards, Lance/Orbiting Array, Magnet, Phase Shifter, cloak/smoke/jammer, heal beacon (CP22-24).
- [ ] Heat layer and armour grid: design pass with you first (G's heat is on hold).

## 2. Drones and vehicles
- [ ] Drones: megaswarm clones, drone kits and paint, enemy drones, hit effects and sound, drone behaviour tuning, the Mythic bay.
- [ ] Vehicles in `VEHICLES.md` order: tank (tracks), APC with expiring subunits, hover/drone craft, fixed-wing (AI only), naval and water maps. A player-flown helicopter needs its own flight model.
- [ ] Dice bots, sprues and booster packs, trophy shelf, photo mode (`HOBBY.md`).

## 3. Story, shop, economy
- [ ] **Black market** (waves 30 and 115 scenes), **sponsorship contract** (wave 125), the wave-150 Remediation Matrix beat, the six act cinematics (only two authored), the 24 mini-beats.
- [ ] Paint: wash and drybrush layers, decals, an on-screen rack. Body kits: choosing and earning them in the shop (still a flag), the eighth maker's full kit.
- [ ] Scrap, auto-scrap, marketplace, codex, sponsor popup (CP19); Frank's tip engine voice question `[you]`.
- [ ] Open story questions `[you]`: how much of the premise players find alone vs Frank telling; the three new corp names; whether prize money and paint share a currency.

## 4. World and enemies
- [ ] **Multi-level terrain** (floors, ramps, platforms; sim ground height, shot and camera occlusion, nav layers) for fort walls, skyscrapers, the throne platform.
- [ ] Terrain: pieces still to add from the plan (cyberpunk pyramid, crash-site and aftermath sets), per-map era and wear by wave, `Hyper` twins, weather and biome FX, water/ice/lava.
- [ ] Enemies from real grids with the solver (the auto-fill gives the engine), all roles, SquadDirector and bosses with abilities, rivals and the Elite Four, gene pool and style cards.
- [ ] Navigation fields point at player 0 only; AI aims at one point (known findings in `HANDOFF.md`); lives defined but not enforced; the HUD does not show the difficulty tier.
- [ ] War Room learning stages C and D.

## 5. Presentation
- [ ] **Sound**: shot sounds per element and pattern, hit feedback, music (G has SfxSynth and ProceduralMusic to port).
- [ ] Per-synergy hit effects and projectile looks (flame, crystal, bolt, droplet, needle), vortex lensing, bloom, shield bubbles, rust and weathering.
- [ ] Menus (main, pause, settings, keys rebinding), tutorial, minimap, damage paper doll, real lowercase UI text, zoom-lens range readout.
- [ ] Major Tom: sound, camera shake, Scrap reward.

## 6. Modes and platform
- [ ] LAN multiplayer first (host-authoritative; needs the wave plan as data), then co-op, dropship and carrier modes; gamepad/HOTAS.
- [ ] Daily run, Boss Rush, tournament, Frank's Challenges, wager waves; difficulty lives and near-peer scaling.
- [ ] Performance pass (enemy cap, LOD, 30-minute soak), release packaging.
- [ ] Not doing (decided): internet multiplayer, accounts, real-money features, player-data uploads, playable flyers for now.
