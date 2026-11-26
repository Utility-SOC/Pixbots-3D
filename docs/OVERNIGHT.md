# What was built overnight (2026-11-25), and how to look at it

You went to bed and asked for as much as possible with no playtesting. Everything below is pushed to `main`; each item has a line in `docs/TODO.md` with what is not done. **Nothing here has been played by a person.** Features that change how the game feels are behind flags.

## Try these first (copy and paste, from the Pixbots-3D folder)

| What | Command |
|---|---|
| The new game start (maker + bot on one screen) | `target/release/pixbots --new-game-at maker` |
| Enemy assassins cloaked (wave 8+) | `target/release/pixbots --enemy-wave 10 --wave --fire` |
| A kit at every tier | `target/release/pixbots --kit shadow@0 --garage` ... `shadow@5` |
| Paint recolours a kit | `target/release/pixbots --kit aegis@3 --paint "money 9999\nscheme sun,cherry,sky" --garage` |
| Procedural enemies | `target/release/pixbots --procedural-enemies --wave --fire` |
| A boss at wave 150 (and every 10th wave) | `target/release/pixbots --bosses --start-wave 150 --wave` |
| The modtools (windows: not seen by me) | `cargo run -p pixbots_tools --features gui -- gui` |
| The modtools check | `cargo run -p pixbots_tools -- check` |
| Pressure numbers | `target/release/pixbots --kpi-bench --build heartwood_testbed --kpi-waves 12` (add `--soft-damage --power-scaling`) |

## Behind flags (off until you say)
`--procedural-enemies`, `--bosses`, `--soft-damage`, `--power-scaling`. The KPI report (`perf/kpi_baseline.json`) says the Heartwood testbed still wipes every wave untouched even with both balance flags on: the clamp is too low for it.

## On by default, changes how the game plays
- Enemy cloaks (assassins from wave 8): they walk in unseen and show themselves within about 30 m, when they fire, or when hit.
- No endless kiting: a bot only backs away while its target is farther than half its preferred range (the game's configuration only).
- New game: title, one maker screen (Tab picks the first bot), start. Frank's welcome scene is no longer in the way.
- Championship characters: archetypes (Dan barbarian, Hrothgar wizard, Evan rogue, Frank wildcard, Joe ranger), per-character wobble, their own kit tier and paint, and a cutout scene before each match.
- Volume sliders on the settings page, boss music, wave stings, a button click.
- Paint now recolours the body kit you wear.

## Things I could not check
- The modtool windows on screen; the championship run unattended (a sleeping display stalls the window: I checked with tests); every balance number; the cutscene camera start; lightning arcs by eye.

## Desktop shortcuts
- `Pixbots3D-Overnight.desktop`: the Heartwood testbed with `--procedural-enemies --bosses --soft-damage --power-scaling` (bosses every 10th wave).
- `Pixbots3D-Overnight-Mythic.desktop`: the same plus `--mythic-enemies` (every enemy component Mythic).

## The modtools (see `docs/MODTOOLS.md`)
Desktop shortcut `Pixbots3D-Modtools.desktop` (or `tools/modtools.sh`). Tabs: Scenes, Characters, Animation, Characters (figures), Kits, Terrain, Cameras, Files, Builds, Mods, Check. Data tables you can edit in Files: enemy roles, characters, kit tiers, waves, weapons, shots, tiles, loot, cameras. Mods overlay `config/` file by file (`mods/<name>/`); `pixbots_tools check --mods` and `pack`.

## More things to try
| What | Command |
|---|---|
| A routing puzzle | `target/release/pixbots --puzzle 3 --garage` |
| A hand-made table | `target/release/pixbots --terrain-file config/terrain/sample_arena.json` |
| A character made in the tool, in a scene | `target/release/pixbots --cutscene <scene using "fig:pip">` |
| Heat on | add `--heat` |
| Masochism level 2 | add `--masochism 2` (needs level 1 cleared on this maker; `PIXBOTS_MASOCHISM_FORCE=1` skips that) |
| Today's daily run | the title screen's DAILY RUN, or `--daily` |
