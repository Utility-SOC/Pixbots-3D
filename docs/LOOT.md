# Loot (ported from Pixbots-G's `LootManager.gd`)

Where: `crates/pixbots_sim/src/loot.rs` (pure rules, 8 tests) and the pickup/haul code in `world.rs`. G is read-only; nothing there changed.

## What an enemy sheds
- Each destroyed enemy rolls once per tile it carries (its template's `kit`, taken from its stock build): base chance by rarity 30/18/12/3/0.5%.
  Mythic climbs 0.2% per wave to 8%. Structural plumbing (cores, returns, links, intake, actuator) is x0.12, Microcores x0.3; Mythic is exempt.
- Streak: +3% per wave since your last garage visit (Tab sets the garage wave). Discovery: x1.5 for tile types you never owned.
  Anti-flood: each recent drop of a type damps it (x0.8 each, floor 0.35), halved every wave. Pity: after 6 dry kills, +0.4% per kill up to +12%.
- A dropped tile can come out a tier better (8% rising to 28%, rarely two). Plumbing is never boosted.
- 3% of ordinary kills also shed a whole procedural part (slot and rarity; its hex shape is generated when equipped, which needs the garage editor).
- Bosses (no 3D boss yet; the code path exists and is tested): always a part (30% Legendary), tiles at 50%; the 25th-wave boss sheds one Rare-or-better non-plumbing tile and a Legendary part.

## In play
- Drops pop onto the table around the wreck as a spinning cube in the rarity colour (grey, green, blue, gold, magenta; parts are bigger; Rare and up get a light beam). Walk within 11 m to take one.
- Whatever you leave behind flies into the haul when the next wave starts (no loot is lost to a missed pickup; G's "haul at risk" economy is deliberately not ported yet).
- HUD: haul totals top right and a toast per pickup in its rarity colour.
- The haul and loot state are in the sim hash; rolls come from the seeded `loot` stream, so replays agree. The perf baseline was re-baselined for the new hash words.

## Debug panel (F4)
Open with F4. Up/Down choose a tile type, Left/Right the rarity, Insert grants the tile, Backspace grants a part of that rarity. Grants go through `World::debug_grant` and are not part of the replayable command stream.
`--loot-demo` (with `--wave`) kills the first wave at once, opens the panel and grants three tiles, for screenshots.

## Not ported yet (needs the garage editor or other systems)
Mod chips, brand/sponsor tiles, Remediation Matrix, ghost (champion) loot, meta-progress multipliers, auto-scrap, haul-at-risk and extraction, the tile inventory screen (the haul is counted and listed in toasts only), equipping a part's generated shape.
