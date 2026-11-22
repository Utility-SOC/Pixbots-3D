# Packet to shot, and the charge meter (built 2026-11-21, behind `--packets`)

**Status: on by default again (2026-11-21), with the new `starter` build.** It was briefly the default with G's `full_auto` build and the player found the weapons broken. The cause was the build: one arm made 561 damage and the other 117 (a 5x imbalance), both mounts took their packet from the side so every shot veered 15 or 35 degrees off the reticle (which reads as a short range), and legs and head looped. `--no-packets` brings back the four hand-made weapons.

Until now the four weapons (kinetic, vortex, explosive, nuclear) were hand-made numbers, and the energy flow (`GARAGE_EDITOR.md`) was only feedback. With `--packets` every weapon mount fires the shot its energy makes, so the garage edits change the fight.

## What a mount fires (`pixbots_build::shots`, ported from G's `_fire_combined_projectile`, scaled to this game)
- **Damage** = the energy that reaches the mount in a volley x the tile's power multiplier (rarity and level: x1, 1.2, 1.5, 3, 5, plus 10 percent per level above 1) x 3 (`DAMAGE_PER_ENERGY`), capped at 1,500. A common reactor into a common mount is 30; amplifiers, rarer tiles and bigger reactors multiply it.
- **Projectile by the dominant element:** fire and explosion throw an explosive shell (a nuclear warhead at 900 damage or more; the burst grows with the cube root of the damage), vortex throws an orb whose pulses carry the damage, everything else (raw, kinetic, pierce, ice, lightning, poison, vampiric) a kinetic bolt coloured by its element and fatter with more damage. Elemental *effects* (burn, chill, shock, poison, leech) are not ported: those bolts deal plain damage.
- **Aim:** the face the packet entered the mount by turns the shot (G: 15 or 35 degrees either side, or right round for a head-on entry; the sign may be mirrored against G).
- **Rate:** every mount has its own interval, `0.14 s x sqrt(damage / 64)` (at most 1.2 s), so a heavy mount hits hard and slowly and damage per second grows with the square root of damage per shot. On G's stock demo builds an enemy's weak-shot damage per second lands at 257 to 651, around the old enemy's 410.
- A Microcore with no element set makes RAW energy and a Core Reactor kinetic (G's rule; found while checking the loadout's shots).

## The charge meter (your rule)
- **Holding fire sends weak shots** (35 percent of the shot's damage) on each mount's interval while a **charge meter** fills over 1.6 s.
- **A full meter sends one full-damage shot** (all ready mounts at 100 percent) and empties. Holding fire gets you a full shot about every 1.6 s among the weak ones.
- Let go and the meter **holds for 0.6 s, then drains over 3.2 s**, so you can tap to spend a stored charge.
- The HUD shows a **CHARGE** bar above the bottom hints (bright and "CHARGED - FIRE FOR FULL DAMAGE" when full); the four-weapon roster is hidden in packet mode.
- **Enemies fire weak shots only** and have no meter: their burst rhythm is their rhythm. So 35 percent of a mount's damage is "what anyone gets for holding the trigger" and the charge is the player's edge. Tune: `WEAK_SHOT`, `CHARGE_SECONDS`, `CHARGE_HOLD_SECONDS`, `CHARGE_DRAIN_SECONDS` in `pixbots_sim::weapons`.

## Garage
With `--packets --editor`, the panel lists each fed mount ("R ARM 561 DMG 2.4 PER S RAW") with the hold-fire damage per second and the charged volley's total; the inspector says what a hovered mount fires. Placing an amplifier in a mount's path, or an infuser, visibly changes both.

## Spicy difficulty (see `DIFFICULTY_AND_CAT.md`)
Enemies are built from the stock builds with every tile one rarity higher, so their mounts get the multiplier and their reactors the bigger output: 2 to 4 times the damage per volley.

## What changed in the sim
`Shot` carries `dmg` and `elem`; `MountSpec` (muzzle, damage, kind, element, angle, interval) per mount, `World::set_mounts`; the charge meter lives on `MechState.charge`; mounts have their own cooldowns. Telemetry now keys damage by element (G's numbers), so the War Room's "recent damage by element" is real in packet mode, and `learned.json` is version 2 (a version 1 file keeps its pressure and drops its style memory). The default game is untouched: no mounts, no meter, hash `9d0b1a6bfe5fcda5`.

## Not done
G's critical hits (random), the Mythic patterns (shotgun, radial, beam, mortar), chopper splits, saturation, accumulator banking, jamming and ambush multipliers; a Lance Mount or Orbiting Array fires nothing (their rules are not ported). **No balance pass:** the constants above are a first guess calibrated to the old enemy's damage output. Enemies cannot yet resist or be weak to an element, so "counter the player's element" is still not something the director can do, though it can now see the elements.

## Starter build, the mythic test build, and how to design a grid (2026-11-21)
- **Shots go where the packet was going.** A packet that enters a mount **head-on** (travelling the way the arm points: west for the left arm, east for the right) fires straight at the reticle. Entering from a neighbouring face veers the shot 15 degrees, from two faces round 35, from behind 180. So end each arm's row **in** the mount with no reflector.
- **`config/builds/starter.json` (the default build):** a Rare Core Reactor in the torso feeding both arms (faces east and west) through one Uncommon amplifier each side, then three Uncommon amplifiers in each arm ending straight in a Weapon Mount. 258 damage per shot per mount, 0.28 s apart, both arms matched, 321 per second each when holding fire (642 together, 516 for a full charge volley), nothing loops or is lost. Legs, head and backpack hold only their links. Test: `the_starter_build_has_two_matched_straight_mounts_and_no_loops`.
- **`config/builds/mythic.json` (`--build mythic`):** the all-Mythic test grid: a Mythic reactor, Mythic amplifiers, a Mythic Weapon Mount in the left arm, a Missile Rack in the right, and a backpack Microcore feeding three more Missile Racks (two straight, one fanned). Every shot is at the damage cap (1500), five mounts, no loops; the backpack racks throw the nuclear warhead. The Mythic firing patterns (shotgun, radial, beam, mortar) and Lance Mount / Orbiting Array rules are still not ported, so every mount fires its plain shot.
- **Check any build:** `cargo run --release -p pixbots_build --example flow_report -- path/to/build.json` prints the outputs, each mount's damage, rate and angle, and the warnings (`-v` for per-hex energy).
- **Order of loading** for `--build NAME`: your saved copy (`~/.local/share/pixbots3d/loadouts`), the game's `config/builds`, then G's loadouts. The garage `S` key saves over your own copy of `starter`.

## The nuclear synergy (2026-11-21)
**Nuclear is the eleventh synergy** (element 10, added to G's core `pixbots_core::hexgrid_sim::SYN_COUNT` = 11 and to G's `EnergyPacket.SynergyType`; G's own tiles and per-synergy arrays stay on the classic ten via `EnergyPacket.CLASSIC_COUNT`). Pick it on any Microcore or Infuser by cycling the element (it is after vampiric). A packet at least 30 percent nuclear (`shots::is_nuclear`) throws the warhead; the old rule (fire or explosion above 900 damage) still does too. A nuclear packet throws the nuclear warhead and its blast (`World::explode_nuclear`) is three shells of the range `R` an explosion of the same damage would have:
- **25 percent** of the damage to everything within **R / 4**,
- **25 percent** within **3R / 4**,
- **50 percent** within **2R**, which **passes through structures** (cover does not stop it) and **through enemies** (every cube in the shell is hit).
A bot at the centre takes it all, one in the middle shell 75 percent, one at the edge of the long shell 50 percent. The two inner shells are blocked by pillars and break terrain; the long one does not touch terrain on its way. Ordinary explosions are now **also stopped by pillars** (new: before, a blast reached round cover), so cover means something against explosives and not against nuclear. Tests: `the_nuclear_blast_is_three_shells_with_the_long_one_through_cover_and_an_explosion_is_stopped_by_cover`, `fire_and_explosion_together_make_the_nuclear_synergy`.

## What shots look like (2026-11-21)
Every synergy has a box-built model and **a shot is every synergy in it, each as big as its share of the packet** (`crates/pixbots_app/src/shotmodels.rs`; the share travels with the shot as `Shot::mix`, from the packet's composition at the mount, `shots::mix_of`). The biggest share leads and the rest trail behind it; each model is scaled by the square root of its share (so its area follows the share) and the whole shot by its damage; a synergy under 8 percent of the packet is not drawn. Enemy shots use the same models matte and darker ("shiny is mine, matte is danger").

| synergy | model |
|---|---|
| raw | red bolts of energy (pew pew) |
| fire | a flame: bright head, ragged flickering tail |
| ice | an icicle: a tapering pale prism |
| lightning | a bolt, straight at the head, breaking into a jagged chain behind (more jagged toward the back) |
| vortex | a tiny black hole: a black core in a spinning glowing ring with spiralling motes |
| poison | a green blob trailing green particles |
| explosion | an AIM-120-style missile: white body, dark nose, a green band, tail fins, mid wings, an exhaust flame |
| kinetic | a bullet: brass case, copper nose, a tracer streak |
| pierce | a spear: a long shaft, a leaf-shaped steel head, fletching |
| vampiric | a drop of blood with two little fangs |
| nuclear | a bomb like Fat Man: a chubby olive egg, a black band, a square box-fin tail (it stands for the fire and explosion in a nuclear packet; the other synergies trail behind it) |

The classic weapons use the same models: the vortex orb is the black hole, the explosive shell the missile, the warhead the bomb (the classic kinetic bullet keeps its tracer). `pixbots --lineup shots` shows every model side-on and several mixes (`review/shots/shot_models.png`). Not done: impact effects per synergy (the lightning does not yet chain between bots, the vortex does not yet look like it pulls), a model for the Mythic firing patterns, and sound.
