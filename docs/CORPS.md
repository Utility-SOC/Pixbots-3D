# The eight makers (working draft)

The first seven are G's existing sponsor brands (`Pixbots-G/scripts/core/BrandRegistry.gd`): their tile specialism stays as G has it. The eighth, Heartwood Biologics, is new to 3D (**approved 2026-11-21**; G has no such brand). Added here: a chassis look and a front. You pick one at the start for your starter bot's look and a signature tile; wave 125 turns the same choice into a formal contract. All eight trace back to the same loop of holding trusts (fiction only).

| Maker | G specialism | Bot look (the body kit; **decided 2026-11-21**, built: `docs/BODYKITS.md`) | Colours and motif | Front / hint |
|---|---|---|---|---|
| Aegis Dynamics | defensive | heavy armour panels, shields, heavy pauldrons (storybook knight plate, Knights of Justice-style cartoon armour broadly) | silver, royal blue, gold; hexagon grid | "A Meridian Holdings company" |
| Velocity Works | mobility | a sleek anime mecha: faired chest, blade-crest helm, swept wing pauldrons, back thrusters | white, orange, graphite; chevrons | Lowell and Vance Logistics owns 30% |
| Farsight Optics | sniper | lithe and sleek with big optics and sleek limb kits, MARPAT-style digital camouflage | camo greens and tans, white, cyan lens, red accent; concentric rings | sells lenses to the Concordat |
| Shadow Systems | cloak | **art deco**: stepped ziggurat shoulders, a sunburst fan, fluting, gold rings (the earlier fantasy look moved out; see Heartwood below) | black, violet, gold; diagonal stripes | a "foundation" for youth sport |
| Keeneye Sensing | sensors | **AWACS parts**: rotodome on a pylon, radar nose, sensor pods, wing fairings (the dice and gambler line stays here) | ivory, brass, green; dot arrays | "a division of" something that has none |
| Prime Circuits | efficiency | **construction equipment**: yellow, utilitarian, safety rails, roll cage and beacon, hydraulic rams, a bucket, hazard stripes | safety yellow, charcoal, steel; circuit lines | Frank's old employer (telemetry division) |
| Gridwork Distribution | power | **the wall of a TNG holodeck**: glossy black panels with a glowing amber grid, very sleek lines | black, amber grid, red, white; cross-hatch | a utility on paper |
| Heartwood Biologics (**approved, built 2026-11-21**: kit, rep, ad, shelf bay) | regrowth | fantasy nature: elves and ents, bark plates, leaf crests, root legs; **Regrowth tiles that heal neighbouring hexes** | moss, bark, leaf green, warm amber eyes | a "conservation trust" |

**Reps are understated, bots are dramatic.** A rep is a tidy salesperson with the maker's logo colour and pattern on his tie, a maker-style pair of glasses, a pocket square and lopsided hair, and only subtle nods to the maker's aesthetic (`WORLD_STYLE.md`). The drama is in the bots: kits are smooth, rounded, decorative shells (not cubes, not voxels) that let players give their bots visual variety.

## Rules
- A look is a bundle of fairings and a body kit on the same hex-driven mech (the garage rules, shapes and hit boxes do not change).
- Mix and match is allowed: each maker's parts can be earned and combined. Cosmetic only, except armour kits (those will live on the heat layer, later).
- The player's starter bot carries stock fairings and a stock body kit of the chosen maker. Extra kits drop rarely or come from the marketplace. Paint is bought in pots from prize money (a body shop, with the paint shop as a subset, unlocks at wave 20).
- No real brands, no real mecha names. The archetypes are genres (tactical, real-robot, super-robot, western, industrial, deco, kaiju), not copies.

## Roles (decided: each maker builds toward a job, eight archetypes, names by vibes)
- **Aegis Dynamics (tactical military contractor):** shield and plating bots, escorts and wall-of-armour builds.
- **Velocity Works (western mecha):** fast skirmishers and brawlers with shoulder launchers.
- **Farsight Optics (real-robot mecha):** snipers, long barrels, aim assists.
- **Shadow Systems (fantasy):** cloaked ambushers and spell-casters: robes that act as cloaks, staff mounts, summoned subunits.
- **Keeneye Sensing (retro-futurist deco):** AWACS-style command bots and subunits: spotting, target painting, drones that expire, the leader of a squad that sees for everyone.
- **Prime Circuits (industrial):** efficiency and logistics bots: reactors, capacitors, repair rigs.
- **Gridwork Distribution (magitech):** power bots: huge single shots, a signature finisher, rune-glow conduits, more magic than technology.
- **Heartwood Biologics (fantasy nature: elves and ents):** regrowth and endurance bots: bark plating that holds, **Regrowth tiles that heal neighbouring hexes**, root-legged treants that are slow and tough; fire is their enemy (a Table Rule hook). The rep is the *Warden*: long silver hair with one braid, bark-brown round wire spectacles, a leaf-green vine tie, a small leaf pin and the faintest point to the ears. The front: a "conservation trust" (the fine print says it owns the land its trees stand on).
Names stay as G has them (vibes); change freely. Chassis kits for each are a later block (needs the garage editor).

## Hints from reps
(Each maker's rep is built as a friendly salesperson: see `WORLD_STYLE.md`, "The makers' reps". Reps are understated; the bots, through their body kits, are where each maker's drama goes.)
Each maker sends a sales rep once (waves 40 Farsight, 65 Keeneye, 70 Gridwork, 80 Velocity, 90 Aegis, 110 Heartwood, 120 Prime, 130 Shadow), each with their own mood and squeeze (`STORY_SCENES.md`). A rep is friendly and polished and lets slip a little too much (or says it on purpose). Reps never explain. Frank handles them with extreme politeness.

## Currencies (decided)
- **Money** (prize money): one currency for paint, body kits and fairings, the component shop, the black market and marketplace.
- **Scrap:** a second currency for component and tile upgrades (and G's salvage loop). Trash auto-converts to Scrap; Scrap is never spent in shops.

## Fantasy builds you can make (Shadow Systems kit, any maker's hex content underneath)
- **Wizard:** a tall, narrow bot. Pointed-hat head fairing, a long robe that hangs over the legs (a fairing skirt; the legs still articulate underneath), a staff as the main weapon mount with a crystal at the tip, a book on the hip, a cloak tile as the "invisibility" spell.
- **Treant (Middle-earth vibe, not a copy):** ancient and slow. Bark-plated torso, root-like legs that splay at the feet, branch arms with leaf-cluster hands, a moss and lichen back, a mossy canopy for a head with two warm glowing eyes, heavy and deliberate in its gait. Repair tiles read as "regrowth"; fire is its enemy (a Table Rule hook).
- Fantasy is a bundle of fairings and a body kit like every other maker's. Nothing about the hex rules changes.

## Vehicles carry spaceship vibes
Tanks, APCs, helicopters and fighters wear hull kits with ship cues: plated hull ribs, engine nacelles and glow strips, canopy domes, antenna masts, hull numbers in a ship-registry font, panel lines. A tank reads like a landing craft; a helicopter like a dropship; a fighter like a starfighter. See `docs/VEHICLES.md`.

## Gambler line
A dice-and-slots bot style (dice fall into the battlefield and grant tabletop-style bonuses; slot reels with matches) is proposed as Keeneye Sensing's deco casino side. See `docs/DICE_BOTS.md`.
