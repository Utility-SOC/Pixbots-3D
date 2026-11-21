# Garage tile editor and energy flow (built 2026-11-21, behind `--editor`)

## What you can do
Open the garage (between waves, or Tab). When the plates lie flat the editor takes over the keys and the mouse:

| Input | What it does |
|---|---|
| Left click | Place the selected haul tile on the hex under the cursor |
| Right click | Lift the tile under the cursor back into the haul |
| Wheel, or `[` `]` | Choose a tile from the haul (the panel at the right lists it, rarity-coloured) |
| `R` | Turn the tile 60 degrees (reflector and conduit rotation, or every face of a core, splitter or router) |
| `T` | Step the tile's element through G's ten (reactor output, infuser, catalyst, filter) |
| `1`-`6` | Switch an output face on or off (E, SE, SW, W, NW, NE); past the tile's rarity limit the oldest face drops, the last face stays |
| `F` | Energy view: plates glow in the element they carry (brighter = more energy), red where energy loops or overloads, dim where nothing flows |
| `Z` / `X` | Undo / redo (moves the tile between the bot and the haul too) |
| `S` | Save to `~/.local/share/pixbots3d/loadouts/<launch name>.json` (G's own folders are never written) |
| `A` `D`, Enter, Tab | Unchanged: swing the view, start the wave, drive view |

The keys above only apply while the plates are flat; none of the drive bindings change. Editing is refused mid-wave (the view still works).
The inspector (lower left) shows the hovered tile's rarity, faces, rotation, element, what a reactor makes, and the energy it carried.

## What is real
- **Energy flow is G's own engine.** `pixbots_core::hexgrid_sim` (the code G's Rust bridge calls) runs the packets. `pixbots_build::flow` ports G's tile table (`RustGridSim._describe_tile`, stat defaults from `tiles/*/stats.json`) and G's order (`MechGridSim._simulate_energy_flow`: torso reactors, then head and backpack and their returns into the torso, then limbs).
- **Two findings from the port** (both have tests): G's bridge fills non-zero defaults (`pre_amp`, `amp_mult`, `range_mult_stamp` and others are 1.0) where `TileDesc::default()` is all zeros, and a zero `pre_amp` silently multiplies a splitter's packet to nothing. And G's bridge decodes a captured link packet without its direction (it resets to east); the stock builds only deliver to a weapon with that rule, so it is kept (`flow::enter_peripheral`).
- Tiles whose energy rules are not ported (Mythic Resonator, Accumulator, Lance Mount, Orbiting Array, armour and special tiles) pass energy through and the inspector says "RULES NOT PORTED". G itself falls back to a slow path for several of those.
- G's stock demo builds carry loops of their own (for example an Energy Intake whose faces the save dropped). The panel names the parts that loop in one line instead of one line per tile.

## What the flow does not do yet
The flow is feedback. It does **not** drive the 3D game's weapons: shots are still the four hand-made weapons, fired from muzzles at the build's weapon mounts. Turning a packet into a shot (G's `packet_tax`, saturation, mount patterns) is the next framework step. What an edit does change in play: the hit cubes (a module is tougher than armour), mass and mobility, the muzzles, and the look.

## Where things live
- `crates/pixbots_build/src/flow.rs` tile table, simulation, report (`BuildFlow`: per-hex energy, outputs by kind, warnings, lost energy).
- `crates/pixbots_build/src/editor.rs` the rules (one tile per hex, fixed tiles stay, links only on a fixed sink hex, face limits by rarity, undo/redo as snapshots, 200 deep).
- `crates/pixbots_build/src/save.rs` G-layout JSON writer; `PIXBOTS3D_DATA` redirects the folder (validation uses it).
- `crates/pixbots_app/src/garage.rs` the session: key map, click actions, haul bookkeeping, panel text, plate tints, and the script language.
- `crates/pixbots_sim/src/world.rs` `Haul::take/give/count`, `World::haul_mut()` (garage edits are out of band like `debug_grant`: a replay of a session with garage edits is not expected to match).

## Scripts (headless screenshots and the validation step)
`--garage-script "grant Weapon_Mount 0; select Weapon_Mount 0; place torso -1 -1; rotate torso 1 1; face torso 0 0 3; element torso 2 -1; undo; redo; flow on; save"` (parts: torso larm rarm lleg rleg head pack). It implies `--editor --garage`.

## Verified
`tools/validate.sh` step 7: a scripted session places, turns, undoes, redoes, saves and renders; the panel region is not blank; the saved loadout reloads, and a bare `--build NAME` resolves with a saved copy present. 20 new tests: flow (splitter split, amplifier, infuser, reflector, link into an arm, overload, determinism, bridge defaults, every G demo build delivers and stays under 100 ms), editor (rules, undo, faces, element), save (round trip, atomic write), garage (haul bookkeeping, panel, tints, scripts, keys).

## Open
- Mouse-hover faces: faces are set with `1`-`6` (the number says the direction; the inspector lists the active ones). A click on a hex edge would be nicer.
- Tile level (Scrap upgrades), chips, expansion hexes, overclock, the shop and the black market are not here; they need Scrap and the money (see `ROADMAP.md`).
- Placing a whole component (the parts in the haul) needs the shape generator; the haul counts them but the editor does not place them yet.
- A bot with no weapon mount keeps its old muzzles (the panel warns); a "no weapons" bot should probably not fire.
- Make `--editor` the default after you have tried it (it changes what left click, right click, the wheel and R T F Z X S 1-6 do in the garage).
