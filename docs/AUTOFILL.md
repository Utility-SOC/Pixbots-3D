# Auto-fill: routing that is optimised, not just connected

**Why.** In G the auto-equip solver grew a spanning tree and repaired it, so connections were made but not optimised, and a deliberately long path (one that winds so more amplifiers sit on it) almost never came out. 3D's solver (`crates/pixbots_build/src/autofill.rs`) is built around the physics instead.

## The physics it uses (all from G's `hexgrid_sim`)
- A packet runs **straight**; an empty hex costs 5 %; at the grid edge it **bounces** straight back (G's own arms rely on this).
- A **Reflector** turns it by its rotation (out = travel + rotation, in 60 degree steps); an **Amplifier** on the line multiplies it (1.2 x the rarity multiplier) and never changes direction, so more amplifiers on the way to a weapon is better; an **Elemental Infuser** converts RAW to its element and adds a flat amount, so it goes first on the route.
- A packet that passes a hex twice (a bounce, a crossing) meets the same tile twice: an amplifier there counts twice.
- A non-Mythic tile carries at most 150 000; and in 3D a shot's damage is capped (`shots::MAX_SHOT_DAMAGE` 1500) and a heavier shot fires more slowly, so energy beyond what saturates a mount is worth nothing. The solver scores by the damage per second the mounts really make, so it **stops adding amplifiers when more would not help** (stage 2 below).

## What it does
1. **Route search.** From every energy source (each face of a reactor, each face of an Energy Intake) a depth-first search over straight runs, reflector turns, edge bounces and self-crossings, to a sink: a weapon mount, a link out to another part, or (for a head or backpack) the return link to the torso. A min-turns table (Bellman-Ford over hex x heading) prunes every branch that cannot finish; the search deepens one reflector at a time so few-turn routes come first and windier ones follow; reflectors already on the board turn the packet for free, and tiles that block it block the route. If a part has no mount and the stock has one, any free hex may take it.
2. **Build.** Reflectors at the turns (cheapest first), infusers first on the route (when an element is wanted), the best amplifiers on the hexes the packet crosses most.
3. **Judge with the real simulator.** Every candidate is scored by `flow::simulate_part` (or, from the garage, the whole bot, so what a torso hands to a limb or a head hands back is worth exactly what the weapons make of it). The best few routes are then tried with fewer amplifiers, down to none, and the count the simulator likes best wins (the same score for fewer tiles wins).

## Guarantees (tests in `autofill.rs`, including 120 random parts and stocks)
It only adds tiles, on free hexes of the part, never more than the stock holds; it never lifts or moves a tile; the result never scores below what it was given (it hands the part back unchanged otherwise); the same input gives the same part; more stock is never worse. A whole-build fill (`fill_build`) first finds how many reflectors each part needs just to be connected and reserves them (so a backpack cannot take them all and leave the torso unconnected: a bug the first version had), then shares the rest and the amplifiers between the torso and the other parts in several proportions and keeps the split the simulator scores best. A stripped stock starter refills to more than its hand-built score.

## In the garage
`U` fills the part under the cursor, `J` fills every part, both from the haul (script: `autofill torso`, `autofillall`). Only reflectors, amplifiers, elemental infusers and weapon mounts are used; what is spent leaves the haul, the edit is one undo step per part and undo gives the tiles back. Works inside a drone's field too (`B` first).

## Not yet
Infusers are only placed when an element is wanted (no garage control for that yet: say which element and it joins the route); splitters (one packet to several mounts) and catalysts, filters and accumulators are not laid; the Mythic tile options (fixed aim, patterns, quanta) are not yet part of the score; it never removes or rearranges what the player built (a "rebuild from scratch" option for enemies and for a messy part is the next step); enemy builds do not use it yet.

## Rebuild (G this part, H all) - added 2026-11-22
`autofill::rebuild` lifts every Reflector and Amplifier off the part (or all parts), adds them to the haul's stock and lays the routes again with the same search. The old pieces no longer stand in the way and are available again, so it reaches layouts a plain fill cannot (long winding routes; a part whose old tiles blocked a better path). Reactors, mounts, links, intakes and infusers stay put (infusers carry a set element). It is judged by the whole-bot score and the original is kept unless the rebuild is strictly better, so it is never worse than doing nothing. One undo step; the haul follows from the tile counts. Starter bot with 40 amplifiers and 8 reflectors in the haul: 1836 to 26528 in a few seconds. Script steps: `rebuild <part>`, `rebuildall`.

Next for enemies: the engine is the same function, run on an enemy's grid with a stock set by wave; enemy builds from real grids are still to do (see TODO section 4).

## Enemies from real grids (2026-11-23)
`pixbots_build::enemygen`: the roster is still G's five demo grids; from wave 10 (packet mode) each is rebuilt by `autofill::rebuild` with a stock by band (5 waves a band: one more amplifier a band up to 30, rarity steps up every 6 bands, a reflector per 3 bands up to 10). Pure function of (build, wave), so replays hold; the roster is rebuilt between waves when the band changes (well under a second per bot) and meshes re-made. Wave 60: gunner volley 130 to 594, pyro 166 to 815, ranger 218 to 1131, assassin 644 to 893; warden unchanged (no better route found). `--enemy-wave N` forces the roster to wave N for looking at late enemies. The stock curve is a first guess: tune it by playing (TODO `[you]`).
