# The modtools

A separate program (`pixbots_tools`) that edits the game's data files. The game has no editor in it. Everything the tool writes is read back by the game's own parsers, and every save is refused if the game would not read it. The old file is always kept as `.bak`.

```
cargo run -p pixbots_tools --features gui -- gui        # the windows
cargo run -p pixbots_tools -- check .                    # check the game's own data (CI uses this)
cargo run -p pixbots_tools -- check --mods .             # check every mod under ./mods
cargo run -p pixbots_tools -- pack mods/mymod mymod.zip  # zip a mod to share
target/release/pixbots --validate-mods                   # the game's own check of every mod
```

## The tabs
| Tab | What it edits | Files |
|---|---|---|
| **Scenes** | cutscene scripts: steps in order, text in place, add, reorder, delete, **Play in the game** | `config/cutscenes/*.json` |
| **Characters** | a character's sheet (colour, voice, idle hum and talking hop) and its clips | `config/characters/<id>/sheet.json`, `clips/*.json` |
| **Animation** | keyframe clips: tracks for x, y, tilt and squash, drag the keys, easing, loop, scrub, a stand-in figure | clips |
| **Characters (figures)** | a character's body: boxes and tapered boxes with colours, three views, **Render in the game** | `config/characters/<id>/figure.json` (use it in a scene as `"figure": "fig:<id>"`) |
| **Kits** | look at any maker's body kit at any tier and in any paint scheme, rendered by the game | `config/tables/kit_tiers.json` (Files) |
| **Terrain** | lay out a hand-made table on a top-down map, **Render in the game** | `config/terrain/*.json` (play it with `--terrain-file`) |
| **Cameras** | the cutscene camera shots (eye, target, lens, push-in), **Render in the game** | `config/tables/cameras.json` |
| **Puzzles** (in Files) | routing puzzles: the part, the fixed tiles, the stock, the goal; every save is solved by the game's solver first, so an unsolvable puzzle is refused | `config/puzzles/*.json` (play with `--puzzle N`) |
| **Files** | every config file as an editable tree (numbers, text, lists, objects) | all of `config/` |
| **Builds** | the garage's hex editor for builds and enemy designs, with the real energy flow | `config/builds`, `config/enemies` |
| **Mods** | make a mod, check every mod, pack to zip | `mods/` |
| **Check** | the whole data check | |

## What is data now (the tables in `config/tables/`, edit them in Files)
| Table | What it holds |
|---|---|
| `enemy_roles.json` | every enemy role: how it is built, how it fights, its kit, shield, healer or jammer, the wave it unlocks, the wave its cloak comes from |
| `characters.json` | the tournament competitors: skill, role, archetype, paint (add a character by adding a row; Arthur must stay) |
| `kit_tiers.json` | tier names, the champion gold, each maker's accent colour and kitted-arm element |
| `waves.json` | how many enemies a wave has (breakpoints) and the floor |
| `cameras.json` | the named cutscene camera shots |
| `tiles.json` | reactor power per rarity, the rarity and level multipliers, amplifier, catalyst and infuser numbers |
| `loot.json` | drop chances, pity, flood decay, rarity boosts |
| `weapons.json` | lightning, seeking, charge, vortex numbers |
| `shots.json` | damage per energy, shot cap, intervals, nuke threshold, banked bonus, heat constant |

With no mod, each table's built-in default is exactly the number the game always used (tested), so nothing moves.

## Mods
A mod is a folder `mods/<name>/` (next to the game's `config/`, or in the player's data folder under `mods/`) with a `mod.json` (`{"name": "...", "version": "1"}`) and files laid out like `config/`. A file in a mod **replaces the file of the same path** in `config/`; the last mod in the load order wins (`mods/order.txt`, one folder name a line, otherwise alphabetical). A mod that does not parse is skipped with a message, so a broken mod cannot crash the game. `docs/mod_example/` is a small one.

## Not yet data
The other tile effects (shields, drones, cloak and the rest are small functions in their own files), difficulty tiers, house rules, paint pots and liveries, the body kits' geometry (code), the cast's built-in figures (code: new characters use figures), tournament schedule and brands, and the story's beat table beyond what `beats.json` holds. Moving them is the same job as the tables above: a struct with today's values as the default and a file that overrides it.

## Story events and the cast (2026-11-26)
- **Events tab**: every scene that plays after a wave, by wave. **New event** (wave, title) writes `config/cutscenes/event_<wave>_<title>.json` (a starter: window, Frank at the counter, one line) and its beat in `config/story/beats.json`, both checked by the game's parsers, and opens it in Scenes. One event per wave. A rep's visit opens his friendly scene (the shop picks the mood).
- **Generated scenes** (`story_*`, `rep_*`) can be edited here: saving marks the file as edited, and `tools/story_scenes.py` / `tools/rep_scenes.py` leave it alone from then on.
- **Cameras**: a `shot` step cuts instantly; add `"glide": SECONDS` for a camera move.
- **Every character is a figure file**: `config/characters/<id>/figure.json` for Frank, the cast and the reps (made by `pixbots --export-cast`; `--force` rewrites them from the code). While a file exists the game draws that character from it; delete it to go back to the code's drawing. Parts may tilt (`roll`) and glow (colours up to 4).

## Tables & ads (2026-11-26)
- **Tables:** each table's room in play, its room at a tournament and its surface (`config/tables/stages.json`, `looks`). Rooms: shop, rails, corner (the shop), skyline (the city), farm (open fields under a big sky), crypt (the stone hall of pillars), none. **Show in play** and **Show tournament** open a two-minute preview on a throwaway save.
- **Wall ads:** the scrolling boards' slogans (`config/story/beats.json`, `wall_ads`): the wave the boards start, how many sets show at once, and each set's wave and lines (one a line, upper case; the tab warns about letters the board cannot draw).

