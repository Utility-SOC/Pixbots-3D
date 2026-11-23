# Pixbots-G (2D) against Pixbots-3D: gaps seen on the tour (2026-11-23)

Sources: tour screenshots (garage, then a run on a tundra map), G's `Status.md` and code. "3D has it" means built here already.

## Run structure and HUD (seen in the shots)
| G has | 3D |
|---|---|
| Header **Wave / Lives**, then an **Extraction in: Ns** countdown and "Extraction Ready! Follow indicator." with a **green compass arrow** to the extraction point | waves start and end with Enter; lives are defined but not enforced; no objective to walk to |
| **Minimap** (map blobs, roads, coloured zones, red enemy dots, your dot) | none (on the TODO list) |
| **Damage paper doll** (bottom right): HP bar, LOST and REBOOT counts, a box per part (head, pack, arms, torso, legs) with a dot per tile by kind (ACT, JET, GUN, LNK, MOD); dims when hit, blinks when rebooting, a destroyed arm or leg greys out | the cube bodies show damage physically, but there is no per-tile readout and no reboot |
| **Capture buff chip** with a timer ("ARMOR -10% DAMAGE 18s") | not built |
| An **orange ring** (zone or storm edge) and fort compounds with walls and gaps | forts exist as terrain, with no zones that act |

## Mechanics in G that 3D lacks (from `Status.md` and code)
1. **Capture points / hold zones** (`ZoneObjective`): fort hold points grant a timed buff (weapons x1.12, damage taken x0.9, speed x1.12, regen 1 %/s; 45 s, at most 3 at once), type shown by ring colour; enemies capture forts too. Cheap to port: a zone with a timer and a buff in the sim, a ring and a HUD chip.
2. **Jammers and cloak** (`Jammer Module`, `Cloak Generator`, scouts and jammer bots; a Jammer can be fed a huge burst): stealth fields that blind enemy targeting. In 3D the tiles exist in the flow table but nothing reads them.
3. **Weather**: sandstorms and blizzards shrink the view and the minimap; ice is slick. 3D has terrain families only.
4. **Lives, reboot and extraction**: a limb or the whole bot can be lost and rebooted; a wave ends by extracting. 3D ends a wave by killing everything.
5. **Switched Capacitor** tiles on hotkey channels (planned in G, not built there).
6. **Phase Shifter**, **Heal Beacon**, shields, Magnet: tiles with live effects in G; mostly inert in 3D.
7. **Garage quality of life** (see TODO "From the G tour"): icons, flow arrows, face popup, search / filter / sort, drag and drop, Sell buttons, Test Range, Auto-Upgrade, Clear Grid, Blueprints, Builds and Parts browsers, a timeline.

## What 3D has that G does not
Destructible cube bodies, the energy replay and delta tooltips, share and part codes, auto-fill and rebuild, drones with their own hex fields, a deterministic sim, the shop and story, the tabletop terrain classes.

## Suggested order
1. Garage quality of life (the tour notes): biggest daily gain, no sim change.
2. HUD: paper doll, minimap, wave and lives line, buff chips.
3. Capture points with buffs, then extraction and the compass arrow (gives waves a goal besides killing).
4. Jammer and cloak behaviour, then weather.

## Scrape of G's `scripts/` for what has not come over (2026-11-23)
Listed from the file names and `Status.md`; "needs" is the dependency.

**Tiles in G with no 3D tile yet:** Cloak Generator, Jammer Module, Smoke Grenade, Status Resist, Reverse Accumulator, Resonator (listed, no effect), Phase Shifter, Lance Mount, Orbiting Array, Magnet, Heal Beacon, Shield Generator and Reactive Plating effects, Shock/Stun/Freeze Guards (exist as loot, nothing reacts to status effects).

**Enemy brains and AI (`ai/`):** SquadDirector, Squad, SquadTactics, SquadTemplate and its mutator and evolution, CoverBrain and CoverSense, HazardSense, SightAndSearch, MovementHabits, PlayerModel, ProfileEvolution, BossBrain with BossEvolution and BossProfile, RivalProfile, GenePool, StockBuildEvolution, TacticGenome, OrdersLog and WarRoomSnapshot. 3D has the War Room learning and one flow-field mover; no squads, cover, search, bosses with abilities or rivals.

**Entities:** Support, Jammer and AntiMissileJammer mechs, EnvironmentalRemediationMech, Drone (3D has drones), CorpseHusk, ExtractionMarker, LootDrop/LootPickup (3D has loot), PartHitbox (per-part hit boxes), StatusEffectRunner (burn, freeze, shock, poison ticking on a bot).

**Hazards and attacks:** Geyser, LavaVent, OilSlick, UnexplodedOrdnance, ZoneObjective (capture points), MineEmitter, MortarShell, LanceBeam, ElementalPuddle, JumpjetResidue, PulseRing. 3D has terrain classes (Rough, Hazard, Spawner) but none of these effects.

**Meta and menus:** BotLeague (screen and simulation), RunCard/ChampionCard (shareable run cards), BossRush, Tournament, Challenges, Daily (seeded run), Credits, Settings, Pause and Main menus, TutorialManager and MazeTutorial, Synergy Codex, Meta panel (permanent upgrades), Orders panel (give drones/allies orders), BrandEmblem, GarageMarket and GarageShop, GarageSponsorPopup, GaragePaintRack.

**Garage tools:** Test Range, Auto-Equip and Auto-Upgrade, Blueprints (saved layouts), PacketInspector, MountPreviewPopup, ComponentDiagramView, TileActionMenu, TileConfigPopup (face ratios for a Mythic splitter, element picker), MechStatusGraph (the paper doll), MinimapOverlay, CaptureBuffHud.

### Done from the tour in 3D (2026-11-23)
Icons on dark hexes with rarity borders, static path arrows (PATHS), the six-direction popup (click a tile; E SE SW W NW NE, plus Turn, Element, Lift), a haul search box (click it and type), sort (name, rarity, count) and type filter, and drag and drop (haul row onto a hex, tile onto another hex; a click without moving opens the popup). Not done: Sell buttons (no scrap currency yet), Test Range, Blueprints, Builds and Parts browsers, the Mythic splitter's per-face ratios.
