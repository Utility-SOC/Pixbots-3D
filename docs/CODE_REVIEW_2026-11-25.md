# Code review of the 2026-11-25 build day (Opus 5.5)

Scope: the roughly 50 Sonnet commits on 2026-11-25 (`5418a95` to `86159e8`): 12,394 lines added in 71 files. `world.rs` grew from 6,192 to
7,666 lines and `main.rs` from 3,252 to 4,136. This is a targeted review of the new systems, the hot files and what disappeared from play;
it is not a line-by-line read of 60,000 lines.

## A. Things you had that you can no longer see in a normal game
**All five restored on 2026-11-25 evening (R1; see the TODO line).**

| What | Why it is gone | Where | Fix |
|---|---|---|---|
| **Every map but the shop table.** Sixteen terrain families exist (city, fort, canyon, wizard, megacity, crash, aftermath, gothic, cavern, ...) with their own stage, surface and room. | The game's terrain defaults to `Family::Mat` and only `--terrain` changes it. The decision "the shop table for waves 1 to 25, then a family per act" (2026-11-25) was recorded and never built. | `main.rs` `Args::terrain`, `stage.rs` | Pick the stage from the act (and vary it inside an act); a table change between acts. |
| **The skyline, farm and crypt rooms (the outdoor skyboxes).** | On 2026-11-24 (`f53d190`) they became "specialist tournament tables", but they are only used with the command-line switch `--tournament` (`args.tournament`). The real championship (`self.tournament`, a different thing with the same name) never looks at it, so no tournament ever shows them. | `main.rs:3986` `look_room` | Use the stage's `tournament` room whenever a championship is running; give each tournament sponsor a room. |
| **The scrolling LED ad boards on the table wall.** | Still in the code and working, but only with the story on and from wave 100 (`config/story/beats.json` `scrolling_from_wave: 100`). A normal run never gets there. | `main.rs:2925`, `ticker.rs` | Bring them in earlier (a few makers at first, more as the story goes) and always in tournaments. |
| **Extraction waves.** | Continuous waves are the default and turn extraction waves off (`world.rs:847` `!self.continuous`); the optional garage exit every 5 waves replaced them. | `world.rs:847` | Bring extraction back as some waves' goal inside continuous play (it was one of the few non-"kill everything" waves). |
| **Frank's welcome scene on a new game.** | P1.5 removed it from the new-game path; the "first time in the garage" replacement was never built. | `newgame.rs`, `main.rs` | Play it the first time the garage opens, as P1.5 says. |

## B. Code that passes its tests but is not right
**R2, 2026-11-26:** 2, 3, 4, 6 and 7 fixed; 1 narrowed (below); 5 and 8 are other tasks (P2.10 and C1).
- **1 (narrowed):** a table that changes an outcome already moves the state hash as soon as it matters, and there are no replays or online games yet, so the real need is that two games can tell they run the same tables. `tables::fingerprint()` gives one number for every gameplay table and the game prints it at start-up (and says whether it is the built-in set). Put it in the LAN handshake when that exists; moving every table into `World` was not worth the churn.
- **2:** the weapon, shot, tile and loot tables are read with serde (`tables::numbers`): a name left out keeps its built-in number (a one-number mod works), an unknown name is an error that says it, a wrong shape names its field, every number must be finite and zero or more; each table keeps only its own extra rules. The old catch-all that wrote any unlisted name into `vortex_flight_min` is gone.
- **3:** each kit declares its three paint channels (`KitDef::palette`), frozen from the old count on the standard bot, so painting is unchanged but no longer depends on the bot's shape or the kit's tier, and the kit is no longer built twice.
- **4:** `design_for` and `boss_for` share one `assemble`; the test now checks that every gun fires, for every role and seed, at every grade from Common to Mythic.
- **6:** the sim no longer reads `PIXBOTS_POWER_DEBUG`. **7:** the enemy cloak is a struct (`EnemyCloak { has, on, quiet }`), hashed exactly as before.

1. **Tuning tables are globals that the sim hash cannot see.** `weapons::tune()`, `shots::shot_tuning()`, `flow::flow_tuning()`, `loot`
   and the wave tables are `OnceLock` globals set once at start-up from `config/tables/*.json` through the mod overlay. They change how the
   sim behaves but are not in `state_hash` or the replay header, so two machines with different mods (or a replay after a table edit)
   drift apart with matching headers. Tests also cannot try other numbers ("first call wins"). **Fix:** a `Tuning` value owned by `World`
   (and the build crate's flow), hashed once at start, recorded in replays; delete the globals.
2. **The table parsers are about five times as long as they need to be, and one is a trap.** Each table is read field by field from a
   `serde_json::Value` (`tables.rs` has 24 hand-written lookups, `story.rs` 28, `puzzle.rs` 15) though serde's derive is already a
   dependency. `parse_weapons` loops over a list of names and matches them, with `_ => t.vortex_flight_min = x` as the catch-all, so any
   name in the list without its own arm silently writes into `vortex_flight_min`. Every field is required, so a mod cannot change one
   number without copying the whole table. **Fix:** `#[derive(Deserialize)] #[serde(default, deny_unknown_fields)]` on each tuning struct
   (defaults = today's constants), plus a small `validate()` for ranges.
3. **Paint guesses a kit's colour channels by counting vertices.** `kit::kit_channels` builds the whole kit a second time just to count
   colours, ranks them by how many *vertices* use them (a big flat plate with few vertices loses to a small detailed piece) and matches
   colours by exact float equality. So "main", "limbs" and "trim" can land on different pieces from kit to kit and tier to tier.
   P3.12 asked for each kit piece to *say* which channel it is. **Fix:** a channel tag on each kit piece (primary, secondary, trim with
   the maker colour as default); delete the counting.
4. **`boss_for` is a copy of `design_for`.** The slot list, the intake clearing and the core-face fix are pasted twice
   (`enemydesign.rs`). And the procedural test checks that *some* mount fires (`specs.iter().any(...)`), where the plan's test is that
   *every* mount fires at waves 1, 5, 10, 20 and 40; only wave-1 parts are tested. **Fix:** one `design(recipe, tier, grow)` with both
   built on it; test every mount at every band.
5. **"Procedural enemies" differ by five numbers.** A role recipe is maker, mounts, reflectors, amplifiers and element, run through the
   generic part generator and the player's auto-fill. Roles do not get their own body shape, AI tactics or movement from the recipe (that
   is P2.10 and P2.6), so a scout and a brute mostly differ in gun count. Fine as a first cut, but not "every role looks and fights
   differently" yet.
6. **The sim reads an environment variable.** `power_multipliers` calls `std::env::var("PIXBOTS_POWER_DEBUG")` at each wave start inside
   the deterministic sim. Harmless today; move logging to the app.
7. **Enemy cloak state is `Vec<[u32; 3]>` with magic indices** (`c[0]` has a cloak, `c[1]` is cloaked, `c[2]` quiet ticks). It works
   but every reader must remember the layout. **Fix:** a small struct.
8. **The KPI bench measures arrival, not fighting** (smart AI off, `kpi.rs:98`; more enemy hit points made waves shorter). Already
   task C1 in `EXEC_PLAN.md`.

## C. Structure (slows every later task)
- **`World` is one struct with about 170 fields, built in a single 4,000-character line** (`world.rs:705`), and the day's systems (heat,
  power scaling, enemy cloaks, enemy shields/heal/jam, bosses, modifiers) went into `world.rs` instead of their own modules. Each
  system has a `step_*`, a few fields and a hash section: move each into `pixbots_sim/src/<system>.rs` holding its own state, as
  `boss.rs`, `zones.rs` and `vents.rs` already do.
- **The `Snapshot` (`world.rs:3896`) is also one line**, with inline blocks that compute heat bits and boss flags; the snapshot clones
  terrain pieces, ground, zones and every list each frame. Predates the day; worth measuring once the game bench is trusted.
- **The longest functions:** `hud.rs draw` 1,014 lines, `main.rs frame` 517, `main.rs new` 472, `terrain_art.rs model` 447,
  `flat.rs build` 342, `main.rs window_event` 286, `state_hash` 266. Not all from this day, but this day added to `frame`, `new` and
  `state_hash`. Split by screen and by system when next touched; do not start a big-bang refactor.
- **Two different things called "tournament"** in `main.rs` (`args.tournament: bool` for the look, `self.tournament: Option<Run>` for the
  championship). That is the cause of the lost skyboxes above. Rename the switch `--specialist-room` or delete it.

## D. Good work worth keeping
The pure bracket crate (`pixbots_tournament`), the boss state machine (`boss.rs`, pure and tested), the mod overlay (`modfs`: small and
clear), crash log and save versioning, the puzzle engine on the real flow simulator, the "hashed only while active" pattern used
consistently, `enable_game_systems` (one place for the game's switches), the edge-margin fix for bots stuck in the wall.
