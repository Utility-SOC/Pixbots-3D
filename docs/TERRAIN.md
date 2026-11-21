# Terrain: classes, catalogue, families and recipes

Generated tables come from `crates/pixbots_sim/src/recipes.rs` (`ART`); the rules are in `crates/pixbots_sim/src/terrain.rs`. The renderer's models are `crates/pixbots_app/src/terrain_art.rs`. Try one: `target/release/pixbots --wave --terrain gothic --nests 1` (families: mat farmland industrial gothic desert wetland forest cavern hyper).

## Classes (what a piece does)

| Class | Bots | Shots | Notes | Base mark |
|---|---|---|---|---|
| blocker | solid | stopped | the pillar and every large piece; the AI paths round it | none |
| cover | step over it | stopped at its height | low walls, hedges, sandbags | yellow |
| rough | slowed (speed multiplier) | pass | rubble, mud, sand, shallow water; broken pieces leave rubble | tan |
| hazard | slowed to 75 percent and burned (damage per second) | pass | oil, lava, thorns, geysers | glowing orange |
| spawner | solid | stopped; destructible | a nest: releases up to 3 swarm bots (12 on the table) every 7 s while a wave is on; they bite, never count as kills, do not block clearing; the nest returns each wave | glowing violet |
| destructible | solid | stopped; has hit points | haystacks, fuel tanks, columns, crystals; shots and blasts break it into rubble | teal |

Colossus pieces (the coiled dragon: body, neck, head, tail curl) are several pieces sharing a theme. Multi-level floors and platforms are the next block.

## Families (grouping of G's 19 map types)

| Family | G maps | Pieces |
|---|---|---|
| mat | the plain tabletop (pillar lattice) | the original pillars |
| farmland | Poppy Fields, Hilly, Lakelands | barn, barricade, crate stack, fuel tank, haystack, mud patch, rubble field, scarab pillar, thorn hedge, windmill |
| industrial | Urban, Military Base, Munitions Range | barricade, container stack, cooling tower, crate stack, fuel tank, jersey barrier, oil pool, rubble field, sandbag wall, scarab pillar |
| gothic | Keep, Crypt, Colosseum, Sports Arena | barricade, broken column, cathedral spire, graveyard, rubble field, ruined hall, sandbag wall, scarab pillar, throne on a great plinth |
| desert | Desert Arches, Beach | barricade, boulder, broken column, crate stack, obelisk, rubble field, sand drift, sandbag wall, sandstone block, scarab pillar |
| wetland | Swamp, Islands | barricade, boulder, crate stack, fuel tank, mangrove knot, mud patch, reed bed, scarab pillar, shallow water |
| forest | Dense Forest, Mountains, Hydrothermal Park | barricade, boulder, crate stack, geyser vent, great tree, haystack, mud patch, reed bed, scarab pillar, thorn hedge, thorn thicket |
| cavern | Caves, Crypt | barricade, boulder, crystal cluster, lava pool, rubble field, sandbag wall, scarab pillar, stalagmite |
| hyper | Dreamscape and the Hyper twins of every map | barricade, crystal cluster, data monolith, energy pylon, floating arch, fuel tank, jersey barrier, oil pool, rubble field, scarab pillar |
| city | Urban grown up: skyscrapers, bombed blocks | barricade, billboard tower, bombed-out block, container stack, fuel tank, jersey barrier, oil pool, rubble field, sandbag wall, scarab pillar, skyscraper, twin tower |
| fort | fortifications from mission walls and star forts to a modern base | bunker, crate stack, fuel tank, hangar, jersey barrier, mission wall, radar dome, ringed earthwork, rubble field, sandbag wall, scarab pillar, star bastion, trench |
| canyon | Zion-style mesas, hoodoos and arches | barricade, boulder, broken column, crate stack, hoodoo, mesa, rock arch, rubble field, sand drift, sandbag wall, scarab pillar |
| wizard | fantasy: wizard towers and standing stones | barricade, cathedral spire, crystal cluster, graveyard, magic circle, scarab pillar, standing stones, thorn hedge, wizard's tower |
| megacity | Blade Runner style: a giant lit pyramid and ad towers | ad tower, barricade, crystal cluster, cyberpunk pyramid, data monolith, energy pylon, fuel tank, jersey barrier, oil pool, rubble field, scarab pillar, skyscraper |
| crash | crashed spaceships and naval hulls | barricade, boulder, crashed spaceship, crate stack, crater, fuel tank, rubble field, scorched scar, vehicle wreck, wrecked naval hull |
| aftermath | a battlefield just after the fight: wrecks, craters, burning hulks | boulder, burning wreck, container stack, crashed spaceship, crate stack, crater, fuel tank, rubble field, sandbag wall, vehicle wreck, wrecked naval hull |

## Catalogue

| Id | Piece | Class | Size (half x, y, z m) | Parameter |
|---|---|---|---|---|
| 10 | crate stack | blocker | 8.0, 7.0, 8.0 | - |
| 11 | barricade | cover | 14.0, 3.0, 3.0 | - |
| 12 | rubble field | rough | 22.0, 1.0, 22.0 | speed x0.7 |
| 13 | oil pool | hazard | 18.0, 0.5, 18.0 | 8.0 damage/s |
| 14 | dice tower | blocker | 6.0, 16.0, 6.0 | - |
| 15 | sandbag wall | cover | 16.0, 3.0, 3.5 | - |
| 20 | haystack | destructible | 9.0, 8.0, 9.0 | 120.0 hit points |
| 21 | barn | blocker | 24.0, 14.0, 14.0 | - |
| 22 | thorn hedge | cover | 20.0, 3.0, 3.0 | - |
| 23 | windmill | blocker | 10.0, 28.0, 10.0 | - |
| 24 | mud patch | rough | 24.0, 0.5, 24.0 | speed x0.6 |
| 30 | container stack | blocker | 14.0, 10.0, 6.0 | - |
| 31 | cooling tower | blocker | 14.0, 34.0, 14.0 | - |
| 32 | fuel tank | destructible | 8.0, 10.0, 8.0 | 80.0 hit points |
| 33 | jersey barrier | cover | 14.0, 3.0, 2.5 | - |
| 40 | broken column | destructible | 4.0, 20.0, 4.0 | 150.0 hit points |
| 41 | ruined hall | blocker | 26.0, 22.0, 18.0 | - |
| 42 | cathedral spire | blocker | 8.0, 40.0, 8.0 | - |
| 43 | graveyard | rough | 22.0, 1.0, 18.0 | speed x0.75 |
| 44 | throne on a great plinth | blocker | 28.0, 22.0, 22.0 | - |
| 50 | obelisk | blocker | 5.0, 30.0, 5.0 | - |
| 51 | sandstone block | blocker | 14.0, 12.0, 14.0 | - |
| 52 | sand drift | rough | 26.0, 1.0, 20.0 | speed x0.65 |
| 60 | mangrove knot | blocker | 10.0, 18.0, 10.0 | - |
| 61 | shallow water | rough | 30.0, 0.5, 30.0 | speed x0.5 |
| 62 | reed bed | cover | 18.0, 3.0, 4.0 | - |
| 70 | great tree | blocker | 8.0, 36.0, 8.0 | - |
| 71 | boulder | blocker | 14.0, 12.0, 12.0 | - |
| 72 | thorn thicket | hazard | 14.0, 1.0, 14.0 | 5.0 damage/s |
| 73 | geyser vent | hazard | 9.0, 1.0, 9.0 | 12.0 damage/s |
| 80 | stalagmite | blocker | 6.0, 22.0, 6.0 | - |
| 81 | crystal cluster | destructible | 8.0, 12.0, 8.0 | 100.0 hit points |
| 82 | scarab pillar | spawner | 5.0, 14.0, 5.0 | 90.0 hit points |
| 83 | lava pool | hazard | 16.0, 0.5, 16.0 | 14.0 damage/s |
| 90 | energy pylon | blocker | 5.0, 30.0, 5.0 | - |
| 91 | data monolith | blocker | 7.0, 26.0, 4.0 | - |
| 92 | floating arch | blocker | 14.0, 24.0, 5.0 | - |
| 110 | skyscraper | blocker | 14.0, 70.0, 14.0 | - |
| 111 | twin tower | blocker | 22.0, 90.0, 12.0 | - |
| 112 | bombed-out block | destructible | 22.0, 26.0, 16.0 | 200.0 hit points |
| 113 | billboard tower | blocker | 10.0, 40.0, 4.0 | - |
| 120 | mission wall | blocker | 34.0, 9.0, 4.0 | - |
| 121 | star bastion | blocker | 22.0, 12.0, 22.0 | - |
| 122 | trench | cover | 30.0, 2.0, 5.0 | - |
| 123 | bunker | blocker | 16.0, 8.0, 12.0 | - |
| 124 | radar dome | blocker | 10.0, 20.0, 10.0 | - |
| 125 | hangar | blocker | 32.0, 14.0, 22.0 | - |
| 126 | ringed earthwork | rough | 40.0, 3.0, 40.0 | speed x0.8 |
| 130 | mesa | blocker | 44.0, 42.0, 32.0 | - |
| 131 | hoodoo | blocker | 6.0, 32.0, 6.0 | - |
| 132 | rock arch | blocker | 22.0, 26.0, 6.0 | - |
| 140 | wizard's tower | blocker | 10.0, 50.0, 10.0 | - |
| 141 | magic circle | hazard | 16.0, 0.5, 16.0 | 3.0 damage/s |
| 142 | standing stones | blocker | 10.0, 10.0, 10.0 | - |
| 150 | cyberpunk pyramid | blocker | 80.0, 100.0, 80.0 | - |
| 151 | ad tower | blocker | 9.0, 48.0, 9.0 | - |
| 160 | crashed spaceship | blocker | 52.0, 18.0, 20.0 | - |
| 161 | scorched scar | rough | 70.0, 0.5, 10.0 | speed x0.75 |
| 162 | wrecked naval hull | blocker | 60.0, 20.0, 14.0 | - |
| 163 | crater | rough | 16.0, 0.5, 16.0 | speed x0.7 |
| 164 | burning wreck | hazard | 8.0, 4.0, 5.0 | 6.0 damage/s |
| 165 | vehicle wreck | cover | 8.0, 4.0, 5.0 | - |
| 100 | dragon body | blocker | 30.0, 12.0, 10.0 | - |
| 101 | dragon neck | blocker | 7.0, 26.0, 7.0 | - |
| 102 | dragon head | blocker | 10.0, 10.0, 12.0 | - |
| 103 | dragon tail | cover | 20.0, 4.0, 5.0 | - |

## How a table is made

A recipe (`recipes::build(family, layout, seed, nests)`) is deterministic: per table rectangle it places one line-of-sight centrepiece (a coiled dragon on some gothic, forest and desert tables), two flanking blockers, a ring of cover near the centre, then scattered area terrain, destructibles, generic cover and blockers up to 56 pieces (about the old pillar density). Nothing solid sits within 90 m of the player's spawn, everything stays on the table, and the whole table is checked: at least 95 percent of open ground must stay reachable from the spawn, or the last solid pieces are dropped until it is.

## Validation (run `tools/validate.sh`)

- Unit tests per class (collision, slow, burn, nests, rubble, blasts), the art table and palettes, determinism per seed, spawn clearance, on-table placement, connectivity for every family on single and L tables.
- A soak per family and layout: a 12-enemy wave for 35 simulated seconds; every living enemy must either arrive near the player or keep moving. A negative control (navigation switched off) was run to prove the test fails when enemies stick.
- Models: every art id builds a finite mesh inside a sane bound, under 3,600 vertices each; a full table stays under 40,000 triangles.
- Perf gate unchanged on the default table (same sim hash). Real GPU: p95 frame time per family with 12 enemies firing, see the validate script (about 11 ms on the HD 4000; the gate is 33 ms).
- GL smoke: every family renders offscreen with no GL error and a non-blank image.

## Requested next (from you, 2026-11-21; not built yet)
Families and pieces to add, beyond the nine above. Existing families map onto some of these (city is the industrial/urban family grown up, castle is gothic).
- **City:** skyscrapers (tall, narrow blockers of mixed heights), plazas, overpasses, bombed-out buildings (half-collapsed shells).
- **Castle** and **fort**, a ladder by era: Alamo-style mission walls, star forts, WWI trenches and bunkers, up to a modern base in the style of Fort Detrick (hangars, gate houses, radar domes). Hill forts (ringed earthworks on mounds).
- **Forest with giant trees:** trunks wide enough to be buildings, root arches, canopies as overhead cover.
- **Mountains and canyons:** Zion-style sandstone walls, hoodoos, arches, mesas, switchback ledges.
- **Wizard's towers** (a fantasy-maker landmark), **giant cyberpunk pyramids** (Blade Runner style, lit faces, ad panels).
- **Crashed vehicles:** a crashed spaceship (hull sections, a long scar), crashed naval vessels (a listing hull on a dry table).
- **Battlefield aftermaths:** just after a battle, before the cleanup: Pearl Harbor after the attack (smoking hulls, wrecked aircraft, oil fires), a convoy wiped out by one cluster bomb (scattered burning vehicle wrecks and craters). Vehicle wrecks and craters only; no people (the tone guard in `docs/STORY_BIBLE.md`).
- **Unique landmarks:** the giant dragon (about 20 bots tall, so about 220 m) and a throne are one-offs: at most one of each, never repeated. See the open questions below.

## Notes before building
- The current dragon is about 60 m wide and 26 m tall: far smaller than the 220 m wish. A true colossus needs a bigger footprint, camera occlusion fade, a longer draw distance and a triangle budget of its own.
- Crashed ships and aftermath fields are mostly cover, rough and hazard pieces (wrecks, craters, burning hulks) and fit the existing classes.
- Multi-level pieces (floors you can stand on, ramps) are the next engine block; skyscrapers, fortress walls and the throne platform want them.
