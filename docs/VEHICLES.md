# Vehicles (design note, not built)

Order and rules from the plan: tank first, then APC with expiring subunits, then hover/drone, then fixed-wing (AI only), then naval and submarines (needs water maps). The player gets a tank chassis at wave 50 and never flyers (for now).

## Movement models (each one is its own sim kinematics, rig, AI and kits)
- **Tank:** tracks (see `docs/TRACKS.md`), a turret that turns independently, slow turning on the spot, momentum.
- **APC:** tank-like and lighter; opens a rear ramp and releases subunits (small, weak weapons, expire after a time). Keeneye Sensing (deco, AWACS) makes subunit-heavy commanders.
- **Helicopter:** hovers, tilts into its movement, strafes freely. **Hover craft:** all axes free, nozzle-driven, in the style of a starfury.
- **Fixed-wing (AI only):** fast, banks to turn, makes strafing passes in straight lines and leaves. Their kits are the visual model for drones.
- **Ships and submarines:** water maps only.

## Spaceship vibes (visual identity)
Every vehicle gets a hull kit with ship cues: plated ribs, engine nacelles and glow strips, canopy domes or bridge bubbles, antenna masts, panel lines, hull registry numbers, a thruster flicker. Tanks read like landing craft, helicopters like dropships, fighters like starfighters. Each maker applies its archetype on top (tactical: olive and stencils; deco: brass and curves; magitech: runes and floating shards; fantasy: bark and sails).

## Gimlet notes
Each new movement model multiplies content: kinematics, body rig, AI, kits and hit-box rules. Do them one at a time, each with a test that the hit boxes match the drawn pose, as the legs do now.
