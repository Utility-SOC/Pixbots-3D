# Heat (P3.6): the case, with numbers

You decided heat is in once damage is tamed. This is the proposal with the KPI numbers behind it; nothing is built (it changes how every build feels, and the damage scale it sits on is still flags). Written overnight 2026-11-26.

## What the numbers say (from `perf/kpi_baseline.json` and `test range`)
| Bot | Damage per second | Waves cleared in | Damage taken |
|---|---|---|---|
| Starter | about 580 | times out (cannot kill a Common ranger in 120 s) | 9 to 27% of body |
| Heartwood testbed | about 57,500 (100x) | 6 to 7 s | none (shield only, up to 59% vs Mythic) |

Soft compression (`--soft-damage`) brings the testbed's shot from 50,000 to about 3,900, but its rate and its mount count do not change, so its damage per second falls only about 13x. Enemy power scaling (`--power-scaling`) is clamped at 20x. The testbed is still a hundred times a starter. **Heat is the cost that should apply to the rate, not the shot.**

## The proposal (one rule)
Every part has a **heat budget** `B = 40 + 12 x hexes_with_tiles x (1 + rarity/2)` per second (a limb with 10 active hexes at Mythic is about 400). A mount makes heat at `h = shot_damage / interval / K` per second while firing, with `K` chosen so a starter's arms run at about 40% of budget (so a starter never overheats). A part's heat rises by `h - cooling` where cooling is `B`; above 100% **the part vents**: its mounts stop for 2 seconds (the tell is a steam effect and a sound), and heat drops to 30%. A shield generator draws `0.5 x` its pool regeneration as heat on the torso.

With `K = 580 / (0.4 x 200) = 7.25` (the starter's arm at 290 DPS against a budget of about 200): the testbed's arm at ~28,000 DPS makes 3,900 heat a second against a budget of about 480, so it vents after about 0.13 seconds of fire every 2.1 seconds, a duty cycle of 6%: its effective DPS falls from 57,500 to about 3,500, still six times the starter. That is the intended shape: a beast, but a beast that has to pick its moments.

## Why one rule and not a heat stat on every tile
- It is checkable with the KPI bench before it ships (the bench already reports waves and damage taken).
- It is visible: one bar per limb on the HUD, one sound.
- It leaves routing the main skill: long amplifier chains still make bigger shots, and the player decides whether to spend them in one burst or spread them (more mounts, lower damage each, lower heat per mount).
- Charged mounts (accumulators) become the answer to heat: a banked volley is one shot, so a Siege build fires rarely and never vents.

## What I would build, in order
1. `heat.rs` in the sim: the per-part state, the vent window, hashed only while on (`set_heat_enabled`), tests (a starter never vents, the testbed does, venting stops fire and ends).
2. The HUD bars and the vent sound.
3. KPI runs with heat on, written to `perf/kpi_baseline.json`.
4. Enemy heat the same way (enemy builds are routed by the same flow): the Mythic enemies vent too.

## The questions I would ask you
1. Is a 2 second vent the right length, or do you want longer and rarer?
2. Do shields heat the torso (I would say yes: it makes the Bulwark pack a choice)?
3. Does venting also stop shields and healing (I would say no: only mounts)?
