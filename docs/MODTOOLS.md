# The modtools

A separate program (`pixbots_modtools`, beside the game in a download; `pixbots_tools` is its command line) that edits the game's data files. The game has no editor in it. Everything the tool writes is read back by the game's own parsers, and every save is refused if the game would not read it. The old file is always kept as `.bak`.

```
cargo run -p pixbots_tools --features gui --bin pixbots_modtools   # the windows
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
| **Kit editor** | pieces of your own on any part of a bot, over any maker's kit (see below) | `config/sculpts/<name>.json`, or the kit your own bot wears |
| **Terrain** | lay out a hand-made table on a top-down map, **Render in the game** | `config/terrain/*.json` (play it with `--terrain-file`) |
| **Cameras** | the cutscene camera shots (eye, target, lens, push-in), **Render in the game** | `config/tables/cameras.json` |
| **Puzzles** (in Files) | routing puzzles: the part, the fixed tiles, the stock, the goal; every save is solved by the game's solver first, so an unsolvable puzzle is refused | `config/puzzles/*.json` (play with `--puzzle N`) |
| **Files** | every config file as an editable tree (numbers, text, lists, objects) | all of `config/` |
| **Builds** | the garage's hex editor for builds and enemy designs, with the real energy flow: place, remove, turn and move tiles (links and intakes too), and set a weapon's charge, pattern, warhead and groups | `config/builds`, `config/enemies` |
| **Game modes** | the numbers each multiplayer mode is played by, and modes of your own (see below) | `config/modes/<mode>.json`, `config/modes/custom/*.json` |
| **Language** | translations: English on the left, yours on the right | `config/lang/<code>.json` |
| **Sound import** | turn a recording into music the game plays (needs ffmpeg and basic-pitch) | `config/music/<garage\|combat\|boss>.mid` and `.instruments.json` |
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

Numbers have limits, so that no table can stop the game: 0 to a billion in `tiles`, `loot`, `weapons` and `shots`, and 0 to a million in `enemy_roles` (`aim_noise` at most 3.2, half a turn). Some have tighter limits of their own; the check names the number. A table with a number outside its limits is not used, and the game says so.

## The kit editor
The game's sculpting studio, with more in it. Pieces made in one open in the other.

- **Add** a cylinder, box, sphere, cone or wedge, or **bring in a model** from another 3D program (`.obj`, up to 4096 corners and triangles, without textures). **Send out** writes the whole kit as an `.obj`.
- **Pick and move** drags a piece over the part. **Brush** pulls, pushes, inflates, flattens, pinches, grabs, rounds and squares, on both halves at once if you like (Shift smooths, Ctrl turns the brush round). **Corners** moves single corners.
- Exact numbers for place, turn and size, any colour, twist, bend, smooth all, finer, and 100 steps of undo.
- **Mirror** a piece, or copy everything on an arm or a leg to the other side.
- **Save** keeps the kit in the game's folder or in a mod, so it can be shared. **Wear it on my bot** puts it on your own bot; what it wore is kept as `sculpts.json.bak`. Close the game first: it reads the file when it starts.
- A kit holds up to 64 pieces. Pieces are looks only.

## Mods
A mod is a folder `mods/<name>/` (next to the game's `config/`, or in the player's data folder under `mods/`) with a `mod.json` (`{"name": "...", "version": "1"}`) and files laid out like `config/`. A file in a mod **replaces the file of the same path** in `config/`; the last mod in the load order wins (`mods/order.txt`, one folder name a line, otherwise alphabetical). A mod that does not parse is skipped with a message, so a broken mod cannot crash the game. `docs/mod_example/` is a small one.

## Game mode rules
A rules file is `{"mode": "coop_waves", "values": {"waves": 20}}`. Leave out what you do not change.

**Why a rules file cannot run code.** It is read as data by one guard (`pixbots_build/src/moderules.rs`): only the listed keys, whole numbers only, each inside its range, at most 16 KB, nothing else in the file. There are no scripts, expressions, paths or commands to abuse, and a file that breaks any rule is ignored as a whole. A LAN host's rules go to the players through the same guard. Keep it that way: a new option should be a new number with a range. If a mode ever needs real logic from a mod, that is a different and much bigger job (a sandboxed interpreter), not a field that names a file or a command.

## Your own game modes
**Game modes > Make your own** writes `config/modes/custom/<name>.json`. A mode is a table, one side or two, up to six capture rings, a clock, and a list of rules of the form *when this happens, do that*. It appears under Game Modes in the multiplayer menu and in `pixbots_host`; `--mode custom:<name>` starts it. When you host one, joiners are sent the file and check it before playing it.

| When | Do |
|---|---|
| `"start"`, `{"at_second": 90}`, `{"every_seconds": 30}` | `{"spawn": {"side": 1, "count": 3, "skill": "hard", "place": "north"}}` |
| `{"side_cleared": 1}` | `{"vehicle": {"side": 1, "kind": "tank", "place": "east"}}` |
| `{"kills": {"side": 0, "count": 20}}` | `{"say": "LAST LINE"}`, `"next_zone"` |
| `{"zone_held": {"side": 0, "seconds": 60}}` | `{"win": 0}` |

`"times": 0` fires a rule every time it comes true; left out, once. Side 0 is the players (or blue), side 1 the table's bots (or red). **Try it with bots only** plays the whole match unseen and says how it ended. The limits (64 rules, 8 actions each, 16 bots per arrival, 32 KB) are in `pixbots_build/src/custommode.rs`; like the rules files, a mode holds only these fixed words and bounded numbers, so it cannot run anything. A genuinely new kind of behaviour is still Rust code in `plugins/pixbots_modes`.

## Hosting several servers
`pixbots_host` (beside the game) runs up to eight servers at once, each with its own mode, seats and port, each a separate row in the multiplayer browser. Its window saves the list to `hosting.json`; `pixbots_host --headless hosting.json` runs that list in a terminal. A server entry takes the same settings as `pixbots --server`, plus `rules` to give one server its own mode numbers. Only one program on a machine can answer the browser's search, so close a game you are hosting from before starting the host.

## Translations
`{"name": "Deutsch", "strings": {"BACK": "ZURÜCK", "WAVE #/#": "WELLE #/#"}}`. Keys are the English text as drawn (case does not matter), numbers written `#`. `config/lang/template.json` lists the lines found in the source; `pixbots --lang-collect` adds every untranslated line you meet to `lang_missing.txt` in the game's folder. Choose the language in Settings, or with `--lang CODE`. The game draws Latin, Cyrillic, Greek, Hebrew, Arabic, Thai, Chinese, Japanese, Korean and other scripts set letter by letter (with GNU Unifont, `crates/pixbots_app/assets/unifont/`). Indic, Khmer, Myanmar, Tibetan and similar scripts need a shaping engine the game does not have. Lines built from names (a part's or a bot's name inside a sentence) only translate when the whole line is in the table.

## Music from a recording
Install [ffmpeg](https://ffmpeg.org/download.html) and [basic-pitch](https://github.com/spotify/basic-pitch) (Python 3.8 to 3.11, numpy below 2):

```
# Linux (Ubuntu, Mint)
sudo apt install ffmpeg python3-venv
python3 -m venv ~/.local/share/basic-pitch
~/.local/share/basic-pitch/bin/pip install basic-pitch "numpy<2"
mkdir -p ~/.local/bin && ln -sf ~/.local/share/basic-pitch/bin/basic-pitch ~/.local/bin/

# Windows (in a terminal)
winget install Gyan.FFmpeg
winget install Python.Python.3.11
py -3.11 -m pip install basic-pitch "numpy<2"
```

Then use the Sound import tab, or `pixbots_tools sound RECORDING OUT.mid`. The conversion also writes `OUT.instruments.json`: up to three instruments (low, middle, high notes) made from the recording's harmonics and the shape of its notes, so the music takes after the original loosely. Delete that file to hear the song on the game's own instruments. You can also put any MIDI file (format 0 or 1, at most 1 MB and 5 minutes) at `config/music/<mood>.mid`; it plays in place of the composed loop. Channel 10 is drums, notes under C3 are bass, pad programs are pads. Only use music you have the right to use.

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

