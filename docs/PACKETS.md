# Packet to shot, and the charge meter (built 2026-11-21, behind `--packets`)

**Status: off by default.** It was briefly the default; the player found that when the charge bar showed up the weapons felt broken (the four weapons and keys 1-4 are replaced, there has been no balance pass, and the held-fire harness cleared no waves). It stays behind `--packets` until it is reworked.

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
