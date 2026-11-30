# Pixbots-3D execution plan (hand-off to Sonnet agents)

Written 2026-11-24 by Opus 5.5 from the analysis in the doc "Pixbots-3D: road to a great game" (claude.ai, the user's account). This file is the
working plan: an agent picks **one task**, reads the task's section and the "Rules for every task" below, does it, and reports back in the format at
the end. Tasks are numbered `P<phase>.<n>`. Do them in order inside a phase unless the task says it can run in parallel.

The goal is a game people love: fun in the first ten minutes and still deep at hour one hundred. Pixbots already has the depth. **Phase 1 is
about the first ten minutes**, and nothing in a later phase should start before Phase 1's exit test passes, unless the user says so.

---

## 0. Where things are (read once)

- Repo: `/home/utility/pixbots/Pixbots-3D` (Rust workspace). Pixbots-G (`/home/utility/pixbots/Pixbots-G`, Godot) is a **read-only spec**:
  read its code to port, never edit or push it unless the user asks in this conversation.
- Crates:
  - `pixbots_core`: hex maths, flow fields, the energy simulator, separation, flight, broadphase. Copied from G on 2026-11-24; G keeps its own copy.
  - `pixbots_sim`: the deterministic 60 Hz world (`world.rs` is about 6,000 lines and is the hot spot), enemy controller (`ai.rs`), perception and memory (`brain.rs`), terrain, zones, vents, ground hazards, status, loot, drones, the cat, extraction.
  - `pixbots_build`: bot builds and hex grids (load and save, the flow solver `flow.rs`, auto-fill `autofill.rs`, meshes `mesh.rs`, body kits `kit.rs`, part generation `partgen.rs`, shapes `shapes.rs`, the shop catalog, stock builds, story data).
  - `pixbots_director`: wave plans and the War Room's learning.
  - `pixbots_audio`: sound with no assets (G's effects, composer, genome and mixer, ported 2026-11-24). Pure and testable.
  - `pixbots3d_core`: shared numbers (mobility, optics, torso capacity).
  - `pixbots_app`: the game. `main.rs` is about 3,200 lines and the second hot spot; also `renderer.rs`, `hud.rs`, `garage.rs`, `flat.rs` (the flat garage screen), `newgame.rs`, `stage.rs`, `menu.rs`, `audio.rs`, `effects.rs`, `scenery.rs`, `warroom.rs`.
- Data: `config/builds/` (player builds: `starter.json`, `mythic.json`, `heartwood_testbed.json`), `config/enemies/` (the enemy roster: assassin, gunner, pyro, ranger, warden), `config/g/` (G's cutscenes, squads, campaign, dialogue and tutorial, for porting; see its README), `config/story/`, `config/cutscenes/`.
- Docs: `docs/TODO.md` (done and open items; add a line per task), `docs/AI_DISCUSSION.md` (the user's answers on enemy AI: **binding**), `docs/G_GAP_ANALYSIS.md`, Pixbots-G's `docs/GAME_REVIEW.md` (G's own review: the "player too powerful" diagnosis applies to 3D).
- Memory notes for the user's decisions: `~/.claude/projects/-home-utility-pixbots/memory/` (`pixbots-world-decisions.md`, `pixbots-design-decisions-2026-11-24.md`, `pixbots-working-rules.md`). Read them.
- Run the game: `target/release/pixbots` from the repo root (it reads `config/` relative to the working directory). Useful switches: `--build starter|mythic|heartwood_testbed`, `--garage`, `--wave` (start fighting), `--shot OUT.ppm` (a screenshot about 0.6 s after launch: `--warmup` does **not** delay it; `--burst N --span FRAMES` for later moments; set `PIXBOTS3D_DATA` to a scratch folder so the run cannot write to the user's save; also mutes audio), `--terrain desert|forest|...`, `--new-game`, `--groups`, `--parts`, `--codex`. Convert screenshots with `python3 -c "from PIL import Image; Image.open('x.ppm').save('x.png')"` and look at them.
- Benches: `target/release/pixbots --sim-bench --players 64 --ticks 20000` prints `ROOM_SUMMARY {...}` with `tick_mean_ms` and `state_hash`. `tools/perf_gate.py` compares with `perf/baseline.json` (tolerance 25%).

## 0.4 Direction and order from here (Opus 5.5, 2026-11-25 evening): read this before section 0.5

**Working mode (the user, 2026-11-25):** keep building without playtests, so unattended hours turn into progress. Skipping the Phase 1
gate was the user's instruction, not a mistake. Flags are fine as long as the "all new systems" desktop shortcut turns every one of them on
at once, so the user can play them together. Docs may carry the next day's date because of the timezone: that is expected.

**What still needs fixing in how the work is done:**
1. **The KPI bench does not measure the game.** It runs with `set_ai_smart(false)` (`kpi.rs:98`), and its wave time mostly measures how long
   enemies take to arrive: multiplying enemy hit points by 110 moved the testbed's wave time from 6 s to 5 s, *faster*. Its balance
   conclusions ("the gap is enemy hit points") are not supported yet.
2. **The AI is the most important part of the game (the user, 2026-11-24) and has had the least work.** P2.5 to P2.9 and P4.1 have not
   been started, and the War Room's learning is shallow (below).
3. **Every new flag goes into the "all new systems" shortcut** (`~/Desktop/Pixbots3D-Overnight.desktop` and its Mythic twin) in the commit
   that adds the flag, and `tools/play.sh` rebuilds before it runs, so the shortcut never plays a stale binary.

### The AI learns the player, persistently (the user, 2026-11-25: binding)
> The AI needs to learn specifically how the player plays, persistently, over time, write those lessons to disk and bring them out on
> replays: wave 1 should be smarter every time I play it because it has lessons from how I play all the way through wave 150 or whatever.

**What exists:** `pixbots_director` saves `learned.json` (in `warroom::data_dir()`) across runs: a `PlayerModel` (damage and kills by
weapon *element*, recent and slow memories), a `Pool` (how well each enemy template and squad tactic did) and a `pressure` number (0 to 4)
that unlocks tactics and adds bots. **What is missing:** it does not learn *how you play* (movement, range, targets, positions, habits). Its
lessons only change which squad is picked and how many bots it has, not how a bot fights. Wave 1 is a single enemy, so nothing it knows
can show up there.

**L1. Record the player's habits (telemetry, cheap, between waves).** Per wave, add to `WaveTelemetry`: the range you fight at
(a histogram), how much you strafe and in which direction, how you dodge (time spent moving while shot at), what you shoot first (role,
nearest, weakest, the one shooting you), where on the table you stand (a coarse heat map: edges, cover, open, rings), when you retreat
(your health share when you back off), your fire groups and bursts (sustained or alpha, your vent and heat habits), your shields and
healing, how you open a wave (rush, hold, flank), what kills you and what you never get hit by. Plain counters added up at events, as
in `LEARNING_WARROOM.md` rules 1 and 3.

**L2. Turn habits into lessons, written to disk.** A `PlayerProfile` in `learned.json` (versioned, sanitised, capped like the rest):
each lesson is a named counter-behaviour with an evidence count and a confidence, for example "holds 80 to 120 m → close inside 60 m",
"strafes left → lead the aim left", "kills the healer first → the healer hides behind the brute", "camps the north-west corner →
spawn on that flank", "retreats at 30% → chase at 30%", "alpha-strikes then vents → rush during the vent". Lessons come from the whole
history (waves 1 to 150 and beyond, every run on this save), decay slowly, and are kept per maker and build style when the evidence
differs. A lesson the player beats (it was used and the player won easily) loses confidence: the player can out-learn it.

**L3. Bring the lessons out at every wave, including wave 1.** At wave start the director hands each bot the lessons that apply to its
role (`AiParams` gains learned fields: engage range, aim lead, target priority, flank side, retreat and chase thresholds, opening move).
Wave 1's lone enemy uses them too: it is still a Common bot with Common parts (learning changes behaviour, never raw stats, as in G), but
it fights like something that has met you before. How many lessons a bot uses grows with the wave and the difficulty (the
user's "dumb early enemies fine" and "possibly cruel" both hold: early bots use one or two lessons, late ones all of them).

**L4. Show it.** The War Room's Pressure tab and P2.11's after-wave sentence name the lessons ("it learned you circle left"); the
first time a lesson is used on wave 1 of a new run, a toast says so. Lessons can be exported and wiped like doctrines.

**L5. Determinism and tests.** Lessons are read at wave start into the wave plan, so the sim stays deterministic and replays record the
plan. Tests: a scripted player who always strafes left produces a "lead left" lesson; a new run's wave 1 bot gets it; the file
round-trips; a corrupt file is set aside; with learning off the bench hashes do not move. Measure with the fixed KPI bench: the same
scripted player takes more damage at wave 1 on run 5 than on run 1.

### The order from here
| # | Task | Acceptance |
|---|---|---|
| R1 | **(done 2026-11-25 evening, see TODO)** **Restore what fell out of play** (`docs/CODE_REVIEW_2026-11-25.md` section A): a terrain family per act with variety inside it; the skyline, farm and crypt rooms in real championships (fix the two "tournament" names); the wall ad boards earlier and in tournaments; extraction as a wave goal inside continuous play; Frank's scene the first time the garage opens. Each into the no-flags game unless it is new behaviour. | Screenshots of three tables, a tournament room and the ad boards from a normal run. |
| R2 | **(done 2026-11-26; B1 narrowed to a fingerprint, see the review)** **Fix the not-quite-right code** (review section B, items 1 to 4, 6, 7): tuning owned by `World` and hashed; serde-derived tables with defaults; channel tags on kit pieces; one enemy design function and the every-mount test at every band. Bench hashes unchanged except where tuning enters the hash (re-baseline once, on purpose). | Tests; hashes; lines removed. |
| C1 | **Fix the KPI bench**: smart AI and `enable_game_systems` on; per-wave first contact, time to kill (first contact to clear), damage taken, deaths; the plain AI as `--kpi-plain`. Re-baseline both builds. Check that more enemy hit points make fights longer before drawing any conclusion. | Old and new tables side by side. |
| C2 | **L1 to L5: the AI learns the player** (above). | The run-5-versus-run-1 test passes. |
| C3 | **P2.5 to P2.9** (hazard sense, squads and tactics, cover and peek, rings, reinforcements): the behaviours the lessons need to steer. Each measured on C1's bench. | Phase 2 KPIs reported. |
| C4 | **P4.1 cruel evolution** on top of the lessons (genomes for squads, the named arch-enemy). | Fitness rises across seeded runs. |
| C5 | **Balance options with the real bench** (OPEN_QUESTIONS 9 to 12). | Present and stop. |
| C6 | The starter's timeouts, the NEXT WAVE ring (P1.4), FIX ROUTING (P1.3), the element gate, signature tiles, the rest of the feel pass, missiles. | Per task. |

**Rule for refactoring (review section C):** move a system out of `world.rs` or `main.rs` when a task touches it, not as a separate big-bang task.

### The queue from 2026-11-26 (supersedes the order above; playtest-dependent work last)
Decisions: `docs/DECISIONS_2026-11-26.md`. Research: `reports/AAA polish for mech arena.md`.
1. **Finish what is in flight:** per-table ads in the modtools, the farm table, six champion kits.
1b. **Vehicles and power-ups (the user, 2026-11-26):** non-mech units enemies use freely and bosses spawn en masse: helicopters (hover over
   the table, ignore walls, rockets), fighter-bombers (very fast, straight lines only, cannot turn: bombing passes edge to edge), tanks (slow,
   armoured, a turret that turns on its own). Power-ups you collect and must use within the current 5-wave block: nuclear rounds (nuclear damage
   on top of your own), a friendly fighter-bomber run, and more. Spec: `docs/VEHICLES_AND_POWERUPS.md`.
2. **Feel and beauty** (research top items): hit flash and hit-stop, trauma camera shake, impact particles, damage numbers, muzzle flash; vertex AO and rim light on the bots, fog, a cheap bloom and the miniature (tilt-shift) look within ~2-3 ms on the HD 4000; UI motion.
3. **Readability:** role silhouettes, enemy colour language, wind-up telegraphs and ground warnings, a fair cloak (shimmer, hum, forced reveal), boss intro, health bar and phase cues.
4. **Loop pacing:** wave-length targets, loot reveal moments, an end-of-wave tally, the NEXT WAVE ring, a death screen that says what killed you and a fast retry.
5. **Elements** from weakest to strongest (nuclear at 50) with the picker lock and first-sighting toasts.
6. **The AI learns the player** (L1-L5) with a War Room dossier; then P2.5-P2.9, cruel evolution and the named arch-enemy.
7. **Content:** signature tiles, missiles (a), kit tiers in the shop, Masochism prestige, the puzzles menu, garage discovery, Joe's figure, the wave-135 rewrite, story lines that react to rivals.
8. **Measure and tune (needs the bench, then play):** C1 bench fix, then the balance defaults (power scaling ceiling 200, soft damage, heat from act 3), the starter's early waves.
9. **Playtest-dependent, last:** sound levels by ear, outside playtests, release builds.

**Rules added to section 1:** 11. "Done" means the acceptance line passed; if it needs the user, say "built, waiting on the user".
14. Look with the tools (`docs/HANDOFF_2026-11-26.md` section 2.5): a scenario or `tools/capture.sh` page for anything visible, and `tools/check_rules.py` passes before a push (the push script runs it). 12. A bench number needs a sanity check: change the input and see that the output moves the expected way. 13. Every new flag goes into the
all-systems shortcut in the same commit.

## 0.5 Status on 2026-11-26 (after two overnight builds; nothing here has been played by a person)
| Task | State |
|---|---|
| P1.1 session log | done and used (`tools/session_report.py`, now with first contact) |
| P1.2 game bench | done (`--sim-bench --game-config`, in the perf gate) |
| P1.3 starters fire | test done; the FIX ROUTING button is not |
| P1.4 table flow | continuous waves with a breather, garage pause and exit are in; the NEXT WAVE ring is not |
| P1.5 new game | one maker screen, Tab for the bot, four keys to start; Frank's first-garage scene not |
| P1.6 sound | volume sliders, boss music, three stings; stereo, `--sound-test`, missile sounds not |
| P1.7 first contact | first_contact in the log; retreat floor (no endless kiting); compass skipped (the radar does it) |
| P1.8 tidy | validate.sh run end to end and fixed; warnings partly cleaned |
| P2.1 KPI bench | done (`--kpi-bench`, `perf/kpi_baseline.json`) |
| P2.2 / P2.3 | built behind `--soft-damage`, `--power-scaling` (the bench says the gap is enemy hit points, not a missing system) |
| P2.4 roles | nine roles in `config/tables/enemy_roles.json` (scout, brute, support, jammer with sim support), unlocked one by one from wave 12; behind `--procedural-enemies` |
| P2.13 procedural enemies | `enemydesign`, behind `--procedural-enemies` |
| P3.1 act one | drafted (`docs/ACT1.md`), every choice marked as mine |
| P3.2 bosses | built behind `--bosses`, every 10th wave, three telegraphed moves, scaling to 7x tall |
| P3.3 puzzles | engine, solver and five lessons, `--puzzle N` |
| P3.4 signature tiles | Heartwood Beacon (double rate); the other seven are not |
| P3.5 missile rethink | open (your decision) |
| P3.6 heat | built behind `--heat` (`docs/HEAT.md`) |
| P3.7 feel pass | hit marker and kill confirm sound with switches; hit-stop, camera kick, damage numbers, wind-up glows not |
| P3.8 ship basics | CI workflow, crash log, save versioning (CI not run) |
| P3.9 playtests | `docs/PLAYTEST_SCRIPT.md` written |
| P3.10 kits | tiers (Uncommon to champion) via `kit_tier`, kitted prize components via `kitted`; kits as `config/kits` files not |
| P3.11 modtools | the full set: see `docs/MODTOOLS.md` |
| P3.12 paint v2 | three channels recolour kits; schemes for characters |
| P4.4 championships | playable with looks, intro scenes, kitted prizes; Grand Championship cast figure for Joe not |
| P4.5 / P4.6 | Masochism levels (`--masochism N`), Daily run on the title with a local best |
| P4.11 moddable game | mod folder, validate, pack, nine data tables; difficulty tiers, house rules, paint pots, kit geometry still code |
| P4.1-4.3, 4.7-4.10, P5 | not started |

## 1. Rules for every task

1. **Branch and push.** Work on `autonomy/world-2026-11`. Commit with
   `git -c user.name=Claude -c user.email=noreply@anthropic.com commit -m "<what changed, one line>" -m "Co-Authored-By: <your model name> <noreply@anthropic.com>"`.
   Push with `tools/push_main.sh autonomy/world-2026-11` (runs the tests and fast-forwards `main`). Push at least every 30 minutes of work.
2. **Never edit tracked files while a push is running** (the script checks out branches; it aborts on a dirty tree). Scratch files go in `/tmp/s/`.
3. **Determinism is sacred.** The sim is deterministic at 60 Hz with seeded RNG streams (`self.rng.stream("name")`). No wall clock, no `HashMap` iteration order, no floats from threads in the sim. The default bench hashes must not change: `sim_bench_64` = `9d0b1a6bfe5fcda5`, `sim_bench_wave` = `337ea9b33d8f7483`. A new sim system is **on in the game and off in benches and tests** (a `set_*_enabled` switch, default off), and it is **folded into `state_hash` only while it is active** (look at how `ai_smart`, `zones_enabled` or fire groups do it in `World::state_hash`).
4. **Every task ships with:** unit tests that would fail without the change; a step in `tools/validate.sh` (pattern: run the named tests, check the count, `ok`/`bad`); a line in `docs/TODO.md` (done items at the top of the done list, with the date and what is still open); a screenshot you looked at for anything visible.
5. **Prove before you claim.** Run `cargo test --release --workspace` and report the numbers. For anything visible, take a `--shot` and look at it. For perf-sensitive work, run an **interleaved A/B** of the old and new binary (build the old commit in a worktree with its own `CARGO_TARGET_DIR`, alternate 4 runs each): the machine is a dual-core laptop and a single perf number is noise. Never say "done" for what you did not run.
6. **Keep it small.** One task, one commit or a few. Do not refactor what the task does not need. Do not add features the task does not name; put ideas in your report.
7. **Hot files.** Only one agent at a time may edit `crates/pixbots_sim/src/world.rs` or `crates/pixbots_app/src/main.rs`. Tasks marked **(parallel-safe)** avoid both.
8. **Stop and ask** (end your report with the question; do not guess) when a task says **USER DECISION**, when a change would alter how the game plays in a way the task does not spell out, or when a rule above would have to bend.
9. **Style.** Plain short comments that say why. Match the surrounding code. No new dependencies without a line in the report saying why (pin exact versions, older than two weeks).
10. **The user's own words win.** `docs/AI_DISCUSSION.md` and the memory notes record decisions (for example "2 s invulnerability after respawn, no backing off", "hazard sense by role: scouts and snipers sharp, brutes and support less", "missiles are a generic body coloured by composition", "fire groups MechWarrior style", "bots 28 mm, terrain unchanged", "leagues by displacement").

## 2. Phase 1: fix the loop (target: about a month)

**Exit test for Phase 1** (an agent runs it and reports the numbers; the user plays it):
- From `--new-game`, the first shot can be fired within 30 seconds of real time.
- A wave of the first five lasts 30 to 90 seconds with the starter bot (from the session log, P1.1).
- Over a 20-minute session, under 30% of the time is in the garage, menus or cutscenes (session log).
- Every starting build fires every weapon mount (test).
- Sound plays for shots, hits, deaths and blasts, and music follows garage and fight (the user listens).

### P1.1 Session log (telemetry, local only)
**Why:** the user feels they spend more time in menus than playing; nobody has measured it. This is also the War Room's food later.
**Do:**
1. New file `crates/pixbots_app/src/telemetry.rs`: a `SessionLog` that appends JSON lines to `<data>/sessions/<unix-seconds>.jsonl` (`<data>` = `warroom::data_dir()`). Never sends anything anywhere.
2. Events (one line each, with `t` = seconds since session start and the sim `tick`): `session_start` (build name, difficulty, terrain), `screen` (`{"enter": "garage"|"fight"|"menu"|"cutscene"|"newgame"|"shop"|"warroom"}`) on every change, `wave_start` (`wave`, enemy count), `wave_end` (`wave`, seconds, damage dealt, damage taken as a share of effective health, kills, deaths), `death` (cause: the last thing that hit the player, its element and owner kind), `tile_placed`/`tile_removed`, `session_end`.
3. Decide the screen from the app state you already have (`self.garage`, `self.cutscene`, `self.menu`, new-game flow, War Room open). Put the decision in one function `fn current_screen(&self) -> Screen` and log on change.
4. `tools/session_report.py <file or dir>`: prints minutes and percentage per screen, wave lengths (median, min, max), time from session start to first shot, deaths and causes.
5. Off with `--shot`, benches and `--seconds` runs (they are not play).
**Tests:** the writer produces valid JSON lines; `current_screen` maps each state; the report script on a fixture file prints the right percentages (put the fixture in `tools/fixtures/`).
**Accept:** the user plays 10 minutes, you run the report, the numbers are plausible. Put the first real report in your hand-back.

### P1.2 A bench and hash for the real game (parallel-safe after you add one World function)
**Why:** the perf gate runs with every new system off, so the game the user plays is unmeasured.
**Do:**
1. In `world.rs`, add `pub fn enable_game_systems(&mut self, cfg: GameSystems)` where `GameSystems` lists exactly what `main.rs` turns on today (look at `main.rs` around the world setup: `set_bot_scale(STANDARD_BOT_SCALE)`, `set_ai_smart(true)`, `set_zones_enabled`, `set_lives_enabled(true)`, `set_extraction_enabled(true)`, `set_status_enabled(true)`, `set_unstick_enabled(true)`, `set_vents_enabled`, `set_ground_enabled`, `set_cat_enabled`). Make `main.rs` call it, so the bench and the game cannot drift apart.
2. Add `--game-config` to `--sim-bench` that calls it, and a wave-bench variant too.
3. Extend `tools/perf_gate.py` with `sim_bench_game` (its own baseline and hash in `perf/baseline.json`). Write the baseline on a quiet machine (ask the user to close browsers; check `uptime` load is under 1.0).
**Tests:** a world with game systems on runs 2,000 ticks and its hash is stable across two runs.
**Accept:** the gate prints all three benches; report the numbers.

### P1.3 Every starting build works out of the box
**Why:** the user hit unpowered arms and had to fix routing before they could fight. The starter must be fun as shipped.
**Do:**
1. Test `every_starting_build_powers_every_mount` in `crates/pixbots_build`: for `config/builds/starter.json`, the Siege variant (see `newgame.rs` `BUILDS`, `siege: true` means the Siege's arms) and each maker's start (see `newgame.rs` `MAKERS` and how the pick is applied in `main.rs`), run `flow::simulate_build`, then `shots::mount_specs`; assert every Weapon Mount and Missile Rack has a shot with damage greater than 0, and both arms fire.
2. Fix the failing builds by running `autofill::rebuild` with the build's own tiles plus a small stock (look at `enemygen::stock_for_band` for the shape), saving the result back to the JSON (`save::save_build`). Keep the look of the hex layout; only the plumbing changes.
3. When the player fits a new part in the garage (`Session::use_part`), if a weapon mount on that part ends up unpowered, show a one-click **FIX ROUTING** button on the flat screen (`flat.rs` action bar) that runs the existing auto-fill for that part. Do not change tiles silently.
**Tests:** the new test, plus a garage test that fitting an arm with an unpowered mount shows the button.
**Accept:** screenshot of the garage with the button; the test list.

### P1.4 Waves start from the table, not from the garage
**Why:** today a cleared wave stops the game and the next one starts from the garage (Enter). That is the single biggest "menus" cost.
**Do:**
1. Read how the phase moves today: `pixbots_sim::Phase` (`Ready`, `Fighting`, `Cleared`, `GameOver`) in `game.rs`, `World::start_wave`, `story_gate()` and the `Deploy`/confirm handling in `main.rs` (`confirm_pulse`, `BTN_CONFIRM`).
2. In the sim (behind a switch `set_table_flow(bool)`, on in the game, off in benches): when a wave is cleared, place a **NEXT WAVE ring** on the table (reuse the zone ring drawing; a new marker type is fine) 40 m in front of the player, clamped inside the table. Standing in it for 2 seconds, or pressing Enter, starts a 3-second countdown and then the next wave. Loot still flies to the haul as today.
3. The garage stays one key away (Tab) between waves and does **not** open by itself. Remove any automatic garage opening after a clear.
4. Story: cutscenes that `story_gate` plays between waves become a skippable overlay capped at 10 seconds that plays when the player opens the garage, or a toast when they do not. Frank's "garage return" line becomes a toast. **USER DECISION** if a specific story beat must stay a full cutscene: list the beats in `config/story/beats.json` that are `Cinematic` and ask.
5. HUD: show "NEXT WAVE: walk into the ring or press Enter" and the countdown.
**Tests:** sim test: clear a wave, the ring appears inside the table; standing in it 2 s starts the countdown; the next wave starts at the end; with the switch off nothing changes (hash test). App test for the screen state.
**Accept:** a screenshot of the ring after a clear; the session log shows garage time dropping (compare with P1.1's first report).

### P1.5 New Game to first shot in 30 seconds
**Why:** the start is four screens deep (title, Frank's welcome, maker pick, build pick), then the garage.
**Do:**
1. Read `newgame.rs` (title, Frank, maker, build) and its `main.rs` wiring (`--new-game`, `--new-game-keys`).
2. New order: title → **one** maker screen (the eight makers in a row, the default highlighted, the build choice as a toggle on the same screen: Hunter default, Siege with a key) → straight onto the table: wave 1 starts after the 3-second countdown from P1.4. Frank's welcome becomes a two-line toast on the table ("Welcome to the shop...") plus his full scene available later from the garage.
3. The first time the player opens the garage, Frank's garage scene plays (skippable).
**Tests:** `--new-game-keys "Enter Enter"` reaches `Phase::Fighting` within a fixed number of frames (test the key sequence logic in `newgame.rs`).
**Accept:** time a run yourself: title to first shot, in seconds; screenshots of the maker screen.

### P1.6 Sound polish (parallel-safe except the boss flag)
**Why:** sound was ported on 2026-11-24 but nobody has listened yet, and there are gaps.
**Do:**
1. **Settings sliders:** Master, Music and Effects in `menu.rs` `Page::Settings`, saved with the other settings (find where sensitivity is persisted and use the same file). Send `Audio::set_volumes`. Remove the `PIXBOTS3D_VOLUME` stopgap once sliders work (keep the env var as an override if cheap).
2. **Boss music:** add `pub boss_alive: bool` to `GameView` (sim, cosmetic; set it when a template with `boss: true` is alive), and use `Ctx::Boss` in `main.rs` `music_frame` while it is true.
3. **More events:** missile launch (a `Fired` with pattern info: add `pattern: u8` to `Fired`), mortar thump, mine blip (`Sfx::MineBlip` when a mine is laid, if mines exist), UI click on flat garage buttons (a quiet `Sfx::Raw` at -12 dB is fine, or add a `click` recipe to `sfx.rs`), wave start sting and wave cleared sting (add two short recipes to `sfx.rs`, tested like the others).
4. **Stereo:** add a pan per voice in the mixer (`Cmd::Play` gets `pan: f32` in -1..1, from the bearing of the sound relative to the camera's facing), and make the app's stream write stereo when the device has two channels. Keep mono working.
5. **Sound test mode:** `--sound-test` plays every effect in turn with its name as a subtitle, then 20 s of each music mood. The user tunes levels by ear; you change `Sfx::base_db` values on their notes.
**Tests:** mixer pan test (left voice louder in the left channel); `GameView.boss_alive` test; new recipes pass the existing sfx tests.
**Accept:** the user listens to `--sound-test` and a fight. Ask them for level notes.

### P1.7 Time to first contact
**Why:** the table is 975 m wide, bots are 0.43 scale with unchanged speeds, and the smart AI now searches. Fights may start late.
**Do:**
1. From the session log (P1.1) add `first_contact` (first tick an enemy fires or is hit) to `wave_end`.
2. If the median time to first contact in waves 1 to 5 is over 15 s, move the spawn ring closer (find where `start_wave` places enemies) and/or raise enemy walk speed by the scale factor. Decided 2026-11-25: **yes, enemy walk speed may rise by the scale factor** if the median first contact is over 15 s.
3. Add a compass arrow on the HUD edge pointing to the nearest enemy the player's team has seen in the last 10 s (use `World::mind_of` data or a new snapshot field), hidden while one is on screen.
**Tests:** spawn distance test; compass placement test in `hud.rs` layout.
**Accept:** median first contact under 15 s in the session report.

### P1.8 Tidy the known loose ends (parallel-safe, small)
- `resolve_build` in `main.rs` still falls back to the user's G save folder for `--build NAME` (convenience). Keep it, but print where the build came from.
- Fix the build warnings in `pixbots_build` (`autofill.rs:393` parentheses, `catalog.rs`/`flow.rs` needless `mut`) and the unused `SHOT_SPEED` import in `world.rs`.
- `tools/validate.sh` has not been run end to end recently: run it, fix or mark stale steps, report the pass count.
- `music_frame` uses `args.terrain` for the table voice; stages can change the table. Use the current table's family.

## 3. Phase 2: pressure and enemies (one to three months)

**Exit test for Phase 2:** with the KPI bench (P2.1) on the two reference builds at Normal: median squad lifetime 15 to 30 s, a wave costs the player 10 to 30% of effective health, over 60% of squads deal damage; and a stranger can name an enemy's role from its outline in a screenshot.

### P2.1 Pressure KPIs in a bench
**Why:** G's review found 394 of 397 squads died before doing anything; 3D has the same numbers race (50,000-damage shots). Balance against numbers.
**Do:**
1. A headless "autopilot" for the player: let player 0 be driven by the AI controller (`AiParams` for team 0) in a bench mode `--kpi-bench --build <name> --waves 1..10 --difficulty normal`, with game systems on (P1.2).
2. Record per squad: spawn tick, death tick, damage dealt to the player. Per wave: player damage taken as a share of effective health (health plus shields).
3. Print `KPI_SUMMARY {...}`: median squad lifetime, damage-taken share per wave, share of squads that dealt damage, wave lengths.
4. Reference builds: `starter` (early game) and `heartwood_testbed` (late game). Run both, save the results under `perf/kpi_baseline.json` (not a gate yet: a report).
**Tests:** the KPI maths on a scripted toy world.
**Accept:** the table of numbers in your report. Do not tune anything in this task.

### P2.2 Damage scale (decided 2026-11-25: the user likes the recommendation, B plus P2.3; still model it with the KPI bench first)
**Why:** damage numbers decide whether any of the AI work can matter.
**Do:** with P2.1's numbers, model three options and present them with KPI estimates (run the bench with each behind a temporary switch, do not commit the switch):
- A. Global rescale: shot cap 50,000 → 5,000, amplifier gains lower, enemy health unchanged.
- B. Soft compression at the mount: `dmg' = k * ln(1 + dmg / k)` with k chosen so a starter's shots are unchanged and a Mythic loop's are about 10x a starter's, not 1,000x.
- C. No change to damage; enemy health and damage follow the player's power (P2.3) only.
Recommendation to include: B plus P2.3. The user already said "No cap yet" about the 50,000 cap, so present this as a choice, not a fix. Stop and ask.

### P2.3 Enemy power follows the player's (after P2.2's decision)
**Do:** at each wave start, estimate player power (smoothed volley damage per second and effective health; an exponential moving average over waves, falling at most 20% per wave so a junk swap before a wave cannot farm it). Enemy health and damage multipliers = power ratio × difficulty factor (Easy 0.4, Medium 0.7, Hard 1.0, the top difficulty 1.3), clamped to [0.5x, 20x] of authored. Behind `set_power_scaling(bool)`; hashed while on.
**Tests:** a stronger build gets tougher enemies; a sudden drop in power lowers them at most 20% a wave; off by default; hash unchanged when off.
**Accept:** KPIs move toward the targets; report before and after.

### P2.4 Enemy roles
**State (2026-11-25 night):** with `--procedural-enemies` the roster has seven roles: the original five plus a **scout** (quick, two light guns, circles at range) and a **brute** (Aegis plating, five guns, wades in), both generated (`enemydesign`), with AI and kits. The jammer and the support need sim work for enemy jammers and shields (the sim only has them for the player), and the hazard-wariness numbers are not in.
**Why:** the user wants all roles (brute, skirmisher, sniper, support, jammer, scout).
**Do:**
1. `pub enum Role` in `pixbots_sim::ai` and a `role` on `AiParams` (or `EnemyTemplate`). Role sets preferred range, strafe, burst rhythm and **hazard wariness** (the user: scouts and snipers notice hazards best, brutes and support less): Scout 0.9, Sniper 0.85, Skirmisher 0.6, Jammer 0.55, Support 0.35, Brute 0.3, multiplied by difficulty (Easy 0.5, Medium 1.0, Hard 1.2, top 1.4), capped at 1.
2. Map the roster in `main.rs` `ai_for` / `load_enemies`: assassin = Skirmisher, gunner = Brute, pyro = Brute, ranger = Sniper, warden = Support (check each build's weapons and adjust).
3. Author three new enemy builds in `config/enemies/`: a Scout (small, fast, one light gun), a Jammer (carries a Jammer Module tile; the sim already has `jam`), a Support (Heal Beacon or Shield Generator). Use the garage or write the JSON; run them through the P1.3 test so every mount fires.
**Tests:** role parameters; each new build loads and fires.

### P2.5 Hazard sense
**Do:** in `brain.rs` and `World::goal_dir`, a wary bot (roll per bot from its wariness, seeded once at spawn) treats as blocked: vent warning rings and erupting vents (`vents.rs`), burning slicks and shells within 40 m (`ground.rs`), and Hazard-class terrain. Implement as a small blocked-cell mask rebuilt every 30 ticks and passed to the flow field build (`NavGrid::field_to` gets an extra blocked set) and to the fight movement (step away if standing in one). An unwary bot ignores them.
**Tests:** a wary bot walks round a vent ring; an unwary one walks in; scouts are wary more often than brutes over 100 seeded bots.

### P2.6 Squads and three tactics
**Why:** the user: "three tactics per role for right now (aggressive, cautious, defensive)".
**Do:** a squad is the group the director spawns together (`pixbots_director` plan). Each squad gets a tactic:
- Aggressive: close to 0.6x preferred range, never retreats.
- Cautious: holds 1.2x preferred range, retreats to cover below 40% integrity, uses cover (P2.7).
- Defensive: holds near its spawn point, a zone or the extraction marker; engages inside its range; chases only 50 m.
The director picks tactics (start: weighted by role; later the War Room learns the weights). Port the shape of G's `SquadTactics.gd`/`Squad.gd` (read them), not their size.
**Tests:** each tactic's range and retreat rule in a scripted world.

### P2.7 Cover and peek (perf-sensitive)
**Why:** the user wants cover and peeking, worried about cost; their idea: only some structures count, and only check periodically.
**Do:**
1. Cover = terrain pieces of class Cover or Blocker at least 0.6x the bot's height. At terrain build, precompute up to 8 cover points round each such piece (ring at piece half-size + bot radius).
2. A Cautious or Defensive bot looks for cover every 2 s (staggered by bot index), never while Aggressive or charging: the nearest cover point within 80 m whose piece blocks the line to the threat. Cap: at most 2 cover queries per tick across all bots.
3. Peek: from cover, step out sideways 1.5 bot radii, fire a burst, step back; repeat with a seeded jitter.
4. Measure with the P1.2 game bench (interleaved A/B). Budget: under +10% tick time with 20 enemies.
**Tests:** a cautious bot ends behind a wall relative to the player; peeks and fires; the query cap holds.

### P2.8 Enemies capture rings
**Why:** the user: capturing should be of value to enemies, with bonuses.
**Do:** in `zones.rs`, enemies can capture an empty ring (same timer); an enemy-held ring gives enemies within 60 m damage taken x0.9 and 1% health a second; the player recaptures by standing in it. Defensive squads prefer to hold rings. HUD and minimap show enemy-held rings in red.
**Tests:** capture by an enemy; the buff applies only near the ring; recapture.

### P2.9 Extraction reinforcements
**Why:** the user said yes to reinforcements while the extraction marker is up.
**Do:** while the marker is open, spawn a replacement squad every 8 s (G used 1.5 s; too fast at this scale: start at 8 s and expose the number), up to a cap of 4 squads, at the table edge farthest from the marker.
**Tests:** reinforcement timing and cap; none when extraction is off.

### P2.10 Bots that look like individuals (parallel-safe: renderer, build crate)
**Why:** every enemy is one of five builds on `Chassis::standard`; the eight shapes in `shapes.rs` (standard, knight, grunt, hulk, titan, skirmisher, brawler, nova) are only a debug switch.
**Do:**
1. Role → shape: Brute = hulk, Skirmisher = skirmisher, Sniper = knight (tall), Scout = grunt (small) or nova, Support = brawler, Jammer = titan with antennas (or the closest; look at each shape). Use the shape when meshing each enemy (`Chassis::shaped`).
2. **A round base under every miniature** (player too): a flat disc 1.2x the bot's footprint, rim painted in the maker's colour (`scenery.rs` has the eight makers' colours). Draw it in `renderer.rs` with the bot; it scales with the bot (`BotDraw.scale`).
3. **Maker kits on enemies:** give each enemy template a maker; apply that maker's `KitSet` (`kit.rs`) and paint scheme.
4. **Seeded variation:** per enemy instance, a seed picks kit piece swaps and a shoulder number decal.
5. `--lineup enemies` screenshot mode (look at the existing `--lineup` handling) showing every role side by side.
**Tests:** every role meshes with its shape; the base scales.
**Accept:** the lineup screenshot. Ask the user if the silhouettes read.

### P2.11 The War Room says what it learned
**Do:** after each wave, one sentence from the War Room (`warroom.rs`, `pixbots_director`'s telemetry): what it saw ("14 lightning kills") and what it changes ("next wave: insulated bots, more snipers"). Show it as a toast on the table and in the garage header. Plain words, no jargon; the voice of "the Trainer" from G (`Pixbots-G/docs/VOICE.md`).
**Tests:** the sentence for a few telemetry fixtures.


### P2.13 Procedural enemies (the user, 2026-11-25: "ideally all enemy templates are procedural, as little hand built data as possible")
**Why:** the five enemies are still authored builds copied from G (`config/enemies/*.json`). The aim is that the final game ships rules, not hand-built bots.
**State now (2026-11-25 night):** `pixbots_build::enemydesign::design_for(role, seed)` exists with a recipe per role and passes the every-mount-fires test for all five roles and three seeds; `--procedural-enemies` uses it in the game; the JSON designs are still the default until the user has compared them (`--lineup enemies`). Remaining: the new roles of P2.4, per-wave band checks, removing the JSON. **Earlier state:** `crates/pixbots_app/src/enemies.rs` makes every enemy through one function, `template(name, design, ...)`, from a *design* (`enemies::design`, the only place that reads the authored files), the wave, and which components are upgraded; wave grading, graded variants per bot, role body kits and the War Room's role telemetry already sit on top of that seam.
**Do:** a generator `design_for(role, seed) -> Build` in `pixbots_build` (use `partgen.rs` for each component's hex shape by slot, rarity and maker seed, `autofill::rebuild` to route the energy, and a role recipe: a role is a short rule set such as "sniper: one long-range mount fed by the best amplifier chain, light legs, a head with sensors", not a file) so any role, any seed and any wave makes a legal, firing bot. Roles come from P2.4 (brute, skirmisher, sniper, support, jammer, scout); the role recipes are the only hand-written enemy knowledge left, and they are small. Remove the five JSON designs once the generator passes the P1.3 test (every mount fires) for every role at every wave band.
**Tests:** every role at waves 1, 5, 10, 20, 40 yields a bot with a core, a powered mount and a legal layout; the same (role, seed) is the same bot; the bench hashes do not move.
**Accept:** `--lineup enemies` shows every role from wave 1 to 40 and none looks like a copy of another.

### P2.12 Readable weapons and the generic missile
**Do:** in `shotmodels.rs` and the weapon mount meshes: barrel length by range, pod size by volley, glow colour by element. Missiles: one generic body (nose, tube, four fins) coloured by its composition (the shot's `mix`: stripes or bands in each element's colour by share). The user decided the generic shape; the rest of the missile rethink is P3.5.
**Tests:** the colour bands for a mixed shot.
**Accept:** a screenshot of a mixed volley.

## 4. Phase 3: a vertical slice (three to six months)

**Exit test for Phase 3:** five to ten outside players (not the user) reach the act boss without help and most ask to play again. Collect their session logs.

### P3.1 Act one definition **USER DECISION**
Write `docs/ACT1.md`: 15 waves on one table family, which waves introduce what (zones, vents, extraction, each new role), the boss at wave 15, the rewards. Base it on `config/story/beats.json` and `config/g/campaign.json`. Present it and stop.

### P3.2 The act boss (and bosses in general)
The user, 2026-11-25: **bosses have more of everything than regular bots, are smarter, are better armed, and after wave 50 can spawn additional bots as support waves.** Build them as recipes of the procedural generator (P2.13) with a boss multiplier on parts, hit points, weapons and AI skill, a smarter brain (the squad and tactic logic of P2.6), and from wave 50 a support-wave summon (extra bots arriving mid-fight; cap and timing to tune with the KPI bench). **Bosses scale past Mythic and have truly enormous hex grids and components, which do not drop** (the user, 2026-11-25): a boss part is not limited to the five rarities or to the shapes of a part a player can own, so its grids are far larger than any player's; **at wave 150 the boss must tower over the player, even a player who has reached a full Mythic build** (unlikely). Build this as a boss scale in the generator (P2.13): rarity above Mythic (extra tiers that only bosses have), hex grids and cube counts that grow with the wave far past the player's limits, an actual size ratio target (for example, at wave 150 the boss is several times the player's displacement and height, checked by a test against a full-Mythic reference build), no loot from its components (its drops are separate prizes), and the renderer and sim scale limits checked (cube count, destruction budget in `docs/DESTRUCTION.md`, frame time, shot ranges across a much bigger body).
Port the shape of G's `BossProfile.gd` and `BossBrain.gd`: one hand-built boss template with three telegraphed moves (a charge with a 1 s wind-up glow, a ring of shots, a summon of two scouts), each readable before it hits. Boss music (P1.6) plays. The user said bosses will later evolve from hand-built seeds (P4.2): keep the moves as data.

### P3.3 First session and the routing puzzles
1. A puzzle mode on the real flow simulator: a small part with fixed tiles and a goal ("get 3 Fire into the mount using two tiles"), scored on tiles used. Eight puzzles that teach reflector, splitter, amplifier, infuser, loop, accumulator, link, mythic face. Opus Magnum style: a histogram of solutions is a later idea.
2. The garage unlocks in stages: the first visit shows only the parts of the action bar the player needs (place, lift, energy flow, start); the rest appear as they become relevant (discovery). Hide the key-list column behind a "?" toggle.
3. Frank's tips come from the Tip Jar on request or after the first failure at that exact thing (see `docs/FRANK.md` and `docs/DREAM_GAME.md` item 28).

### P3.4 Maker signature tiles
**Why:** the user approved; they existed in G (`Pixbots-G/scripts/tiles/brands/`: `AegisJammerShieldTile`, `AllyCloakTile`, `CounterBothTile`, `CounterCloakTile`, `CounterJammerTile`, `MobilityCoreTile`, `PowerGridResonatorTile`, `PowerGridSplitterTile`, `PrimeCircuitTile`, `SensorTile`, `SniperMountTile`, and `BrandRegistry.gd`).
**Do:** one sub-task per tile: read the G tile, port its effect into the flow (`pixbots_build/src/flow.rs`) and the sim where it acts, add it to the maker's stock and to the new-game maker pick (`newgame.rs` `MAKERS[].tile`), a codex entry (`codex.rs`), a tooltip, a test. Heartwood Biologics' signature (decided 2026-11-25): a **Heal Beacon with double its fire rate** (it pulses twice as often; the existing `heal` beacon in `pixbots_build::heal`).

### P3.5 Missile rethink **USER DECISION**
Prepare two or three designs (for example: missiles as slow homing packets whose element mix decides their behaviour; missiles as a separate ammo economy; missiles as area denial) with what each does to pressure and to the garage. The fixed part: a generic body coloured by composition (P2.12). Present and stop.

### P3.6 Heat (decided 2026-11-25: **yes, heat is in**, after damage is tamed (P2.2); still present the numbers)
Prepare the case for a heat/overload cost (G's review item C): outputs above a per-limb threshold make heat; heat above a cap forces a vent window; shields draw from the same budget while firing. Present with KPI estimates from P2.1. Stop.

### P3.7 Feel pass
Hit-stop (2 to 4 frames on big hits, never in benches), camera kick scaled by damage, a hit marker on the reticle, an optional damage-number toggle, enemy wind-up glows before big shots (0.5 to 1 s), a kill confirm sound and flash. Every one has an off switch in Settings.

### P3.8 Ship basics
1. A Windows build: GitHub Actions `windows-latest` job building `pixbots.exe` and zipping it with `config/` (cpal builds there; glutin and winit do too). A Linux tarball the same way.
2. A clean-machine check: the CI job runs `cargo test --workspace` with no G checkout (it is already self-contained: keep it so).
3. Save versioning: a `version` field in the save and settings files, a migration function per bump, tests that load every old fixture.
4. A crash log: on panic, write the message and a backtrace to `<data>/crash-<time>.txt` (a panic hook; the release profile uses `panic = "abort"`, so set the hook early).

### P3.9 Outside playtests
`docs/PLAYTEST_SCRIPT.md`: how to install, what to say (nothing), what to watch, the three questions afterwards, how to send the session log back. The user runs the sessions.

### P3.10 Body kit tiers for every vendor
**State (2026-11-25 night):** a first cut is in: `pixbots_build::kit_tier` adds Uncommon (accent rings), Rare (shoulder plates), Legendary (glowing strips), Mythic (chest core and halo) and champion (gold laurels and halo) on top of each vendor's kit, written `@N` (`--kit shadow@4`); screenshot in `docs/kit_tiers_preview.png`. Still open: the `config/kits/` data files, earning tiers in the shop, the picker UI, champion kit from a tournament trophy.
**Why (the user, 2026-11-25):** each of the eight vendors gets **one kit per rarity** (Common, Uncommon, Rare, Legendary, Mythic: five kits) **plus champion kits** on top, so a kit says how far you are and what you paid or won.
**Do:** look at `crates/pixbots_build/src/kit.rs` (`KitSet`, `SLOT_KEYS`: torso, arms, legs, head, pack, drone) and the vendors' colours in `scenery.rs`. Each rarity kit adds detail to the one below rather than replacing the look, so the vendor stays recognisable from Common to Mythic. Champion kits are a separate line above Mythic: **USER DECISION** before building them on what makes one (a boss kill, a league title in P4.4, a daily-run record, a wave milestone), how many a vendor has (one each, or several), and whether they are cosmetic only. Then: the kit data per vendor, rarity and champion as files under `config/kits/` (not code), the mesh generation reading them, the shop and garage showing the kit's rarity or champion mark on the part, a `--lineup kits` screenshot of all eight vendors at every rarity and with their champion kit.
**Tests:** every vendor has all five rarity kits and a champion kit; an unknown rarity falls back to the one below; the lineup renders.
**Accept:** the lineup screenshot; the user says the five rarities read as a progression and the champion kits read as a prize.

### P3.11 The modtools, part one: a character and script tool (a separate program, not part of the game)
**State (2026-11-25 night):** `crates/pixbots_tools` exists: `check` (CLI, exit status), safe saves, the edit operations (tested), and egui windows behind `--features gui` (scenes, characters, animation timeline; unseen by the user). The game reads `config/characters/<id>/sheet.json` and `clips/*.json` and plays the new `jump`, `bounce`, `vibrate`, `sway` and `play` steps (`pixbots_build::{motion, character, cutscene}`). Open: camera clips, an in-tool preview, clips and sheets for the other characters, the cutscene camera bug.
**Why (the user, 2026-11-25):** "I need to be able to easily update the script/text/cinematic dialogue, but also the jumping/vibrating/etc. for the characters." The tools are **a separate set of programs** that edit the game's files; the game itself gets no editor.
**Do:**
1. **A new crate and binary, `pixbots_tools`** (its own `Cargo.toml` entry in the workspace, so `cargo build -p pixbots_tools` builds it with no GL, no audio, and none of the game's window code; it reads and writes the same files the game reads, through the same parsing code in `pixbots_build` so the two cannot disagree). Plain desktop UI (egui, already pinned in `docs/RESEARCH.md`) or, if that is too heavy, a local web page served by the tool; **USER DECISION** on which (recommend egui, one binary, works offline).
2. **Script editor:** open a scene from `config/cutscenes/`, a beat from `config/story/beats.json` or a Frank line file (`config/frank_lines_a.json`, `b`). Steps (enter, say, move, shot, wait, shake, flip, exit) as a list with the text editable in place, reorder, add, delete, and a **Play** button that launches the game binary on that scene (`pixbots --cutscene PATH`, which exists already) so the preview is the real renderer. Save writes pretty-printed JSON, keeps the old file as `.bak`, and refuses to write a scene the game would not parse.
3. **Character editor:** each character (Frank, Major Tom, each vendor's rep) is a sheet under `config/characters/` (name, colours, voice tag, idle settings) with its motions as numbers: jump (height, speed), bounce, vibrate (strength, rate), sway, lean, enter and exit style, talk bob. Sliders and a looping preview. This needs the game side too: new cutscene step kinds `jump`, `vibrate`, `bounce`, `sway` and per-character idle settings in `crates/pixbots_build/src/cutscene.rs` (today it has `shake` and `flip` only), keeping G's 27 scenes playing unchanged.
4. **Animation editor** (the user, 2026-11-25): a timeline for a character's motions. Tracks for position, scale, tilt, jump, vibrate, bounce and sway with keyframes and easing curves, drag the keys, scrub, loop a clip, and name clips (`idle`, `talk`, `startled`, `cheer`...) that a scene's steps can play (`{"cmd":"play","actor":"frank","clip":"startled"}`). Clips are files under `config/characters/<name>/clips/`; the game plays them in the cutscene player and, later, in the shop and garage. The same timeline is how the camera's shots are authored (a shot is a clip of eye, target and field of view), so the tool also fixes the cutscene camera work. The preview is the real renderer (the tool launches the game on a clip, as for scenes).
5. **`pixbots_tools check`:** the same checks without a window (every scene parses, every actor has a sheet, every beat names an existing scene), exit status for CI.
**Tests:** a scene round-trips (load, save, load: equal); a clip round-trips and evaluates the same in the tool and in the game; every new step kind parses and plays in the game's cutscene player; the checker finds a deliberately broken fixture and names the line.
**Accept:** the user changes one line of Frank's dialogue and one jump height in the tool, presses Play, and sees both in the game, without touching a code file.

### P3.12 Paint v2: three colour channels that recolour body kits (the user, 2026-11-25)
**State (2026-11-25 night):** done as three channels (the three pots main, limbs, trim): `kit::kit_channels` finds a kit's three most-used colours and `kit::recolour` swaps them for the scheme when something is painted; tournament characters have their own scheme and kit tier (`tournament::look_of`). Open: a paint-panel preview on the kitted bot, schemes as data files, painting regular enemies by role.
**Why:** "paint should recolor body kits, and should have four color channels", and (later the same day) "three color channels per piece are cool": the **scheme** has four colours, and a single kit piece uses up to **three colour channels** of them (**USER DECISION**: is that what you meant, or three channels in all?). Today paint has three zones (`crates/pixbots_build/src/paint.rs`: main, limbs, trim, as a `chassis::Palette`) and recolours only the bare chassis: every body kit piece carries its maker's own fixed colours (the `STEEL`, `ROYAL`, `GOLD`, `DARK` constants in `kit.rs`), so a kitted bot cannot be painted.
**Do:** (1) a fourth channel (a **USER DECISION** on the names and what each covers; proposal: main body, limbs, trim, and detail for lights, glow and decals) in `Palette`, the paint shop's zones and Quick Paint liveries (`ZONES`, `ZONE_KEYS`, `LIVERIES` gain a fourth pot; the saved `paint.txt` reads old three-pot files); (2) every colour in every kit piece becomes a **channel reference with a default** (a piece uses at most three of the scheme's channels) (a kit piece says "primary" or "trim" and its maker's colour is that channel's default), so an unpainted kit looks exactly as it does now and a painted one takes the player's scheme; (3) the garage's paint panel shows four channels and previews on the kitted bot; (4) enemies and named characters get a **scheme** (four colours, from data: P2.13 and CHAMPIONSHIPS.md) applied the same way, so Dan's bot looks like Dan's; (5) the wave-1 retail look is unchanged. Paint stays cosmetic: no sim state, hashes unchanged.
**Tests:** a kit with no scheme renders as before (pixel-equal in the lineup); each channel changes only its own pieces; a three-pot paint file loads; a character scheme round-trips.
**Accept:** `--lineup kits` shows one kit in four different schemes; the user paints a kitted bot in the garage.


## 5. Phase 4: depth and return visits (six to twelve months)

- **P4.1 Cruel evolution (War Room stages C and D).** The user: "please invest in those, I want the AI to evolve in a possibly cruel way." Port the shape of G's `TacticGenome.gd`, `GenePool.gd`, `SquadTemplateMutator.gd`, `TemplateEvolution.gd`: squad templates carry a genome (role mix, tactic, ranges, burst timing, target priority); fitness = damage dealt to the player + survival time (it needs P2.1's KPIs to be non-zero, or it learns nothing); selection and mutation between waves; persisted in the War Room data. A **named arch-enemy**: a squad that survives and hurts the player gets a name, paint and a line when it returns (G's `RivalProfile.gd`, `WarRoomNames.gd`).
- **P4.2 Evolved bosses** from the hand-built seeds (G's `BossEvolution.gd`).
- **P4.3 Per-run draft and loadout budget:** pick one of three tiles after each wave; a budget per league so a Mythic hoard does not trivialise early waves.
- **P4.4 Leagues and championships** (the user, 2026-11-24 and 2026-11-25; the design and its answers are in `docs/CHAMPIONSHIPS.md`: read it first, then answer its open list before building). Eight tournaments one per brand in the maker screen's order (Farsight, Aegis, Shadow, Velocity, Keeneye, Prime, Gridwork, Heartwood last) at waves 25 to 200: Common, Uncommon, Rare, Legendary, Mythic, two bonus Mythic ones, then the Grand Championship at wave 200 (everyone in every tournament, the Grand Championship's own five only in the Grand Championship), a tournament every 25 waves that does not advance the wave number, all the named characters in a three-bracket triple-elimination bracket (winners', losers', loser-loser), seeded from the last tournament, matches that are a wave of one named character against the player, a shop board that shows the bracket, prizes by final placement (1st the champion kit of that tournament (one per tournament: its sponsor's brand, the league's rarity); 2nd to 4th a built, partly built and empty backpack; 5th to 10th a kitted then less kitted arm, leg and head; 11th to 13th an empty arm, leg and head; 14th and below hex tiles only; everyone the tournament sponsor's signature tile; each tournament sponsored by one of the eight brands, Heartwood last; whoever loses every match nothing), the first tournament seeded randomly with Arthur on top, no match time limit, the player entered automatically and playing at least three matches. Continues after wave 150. Build order is in the doc.
- **P4.5 Opt-in difficulty modifiers** ("Masochism", Hades-pact style): toggles, clear level N to unlock N+1, cosmetic prestige.
- **P4.6 Daily seeded run** (`daily.rs` exists: wire it to a menu entry and a local best).
- **P4.7 The garage background** (user's spec): the 2D hex grid on a 50% opaque panel; behind it the flattened 3D plates of the part, and behind those the rolled-up bot rotating slowly.
- **P4.8 Photo mode, paint washes, drybrush, decals.**
- **P4.9 Gamepad** (`gilrs`) and a Steam Deck layout; every action bindable.
- **P4.10 Enemies use fire groups** (today they fire group 1 only).
- **P4.11 The modtools, part two: the game becomes moddable, and the tools grow.** The user needs modtools (2026-11-25) as **a separate set of programs** (they share `pixbots_tools` from P3.11), and the game side is what makes them useful. **Do:** (1) list everything that is data already (builds, enemies, story beats, cutscenes, Frank's lines, terrain recipes, and from P3.10 and P3.11 the kits and character sheets) and everything that is still code (tile stats in `flow.rs`, weapon kinds, house rules, difficulty tables, loot tables) and move the second list into `config/` files, one table per file, with today's numbers as the defaults so nothing changes; (2) a **mod folder** (`<data>/mods/<name>/`) with a `mod.json` (name, version, game version) that overlays `config/` file by file, a load order, and a log of what each mod replaced; (3) tools for the other data, one at a time and each its own subcommand or tab of `pixbots_tools`: an **enemy and build editor** (the garage's hex grid, reused), a **kit designer** for P3.10, a **tile and weapon table editor**, a **terrain and table recipe editor**, a **wave and rule editor**; (4) `pixbots_tools check --mods` and `pixbots --validate-mods` that load everything and print every error with its file and line, so a broken mod never crashes the game; (5) `pixbots_tools pack` to zip a mod folder for sharing. Save files and the War Room's learned data stay separate from mods. **Tests:** an overlay replaces exactly the file it names; a broken mod is skipped with a message; with no mods the game and the bench hashes are unchanged.

## 6. Phase 5: toward release (year two)

Steam page (capsule art, five screenshots, a 60-second trailer captured with a scripted camera mode), a demo build flag (act one only), accessibility (element colours paired with shapes for colour-blind players, text scale, an assist mode), more acts, weak-hardware performance (the development machine is an HD 4000 laptop, so this is mostly guarding what exists), then LAN and co-op on the deterministic sim (`replay.rs`, `transport.rs` are the seeds).

### P5.1 The painting minigame and the green stuff minigame (the user, 2026-11-25: "later")
A **painting minigame** (a hobby craft: masking, base coats, washes, drybrush, decals, scored on neatness and colour discipline: `docs/HOBBY.md` item 8 is the contest it feeds) and, alongside it, a **green stuff minigame** (the modelling putty hobbyists use): sculpting **customised kit pieces** by hand (shoulders, crests, helmets, trim) that then wear the paint. Custom pieces are saved as data and can be shared (`docs/SHARE.md` for the share-code shape); the same files are what the modtools of P3.11 and P4.11 can read and write. Not before P3.10 (kits as data), P3.12 (paint v2) and P4.8 (photo mode, washes, drybrush, decals). **USER DECISION** on the controls and on whether a sculpted piece has any gameplay effect (the user's words so far say customisation only).

## 7. Decisions (collect answers before the tasks that need them)

Answered 2026-11-25: retail terrain is the shop table for waves 1 to 25, then a family per act (a stage per act: build it with the story stages, `stage.rs`); the Grand Championship is the sixth league (Frank and Joe compete in it); on Hard and above the bot is locked for a whole tournament; P1.7 enemy speeds may rise by the scale factor; P2.2 soft compression plus power-following enemies; P3.4 Heartwood's signature is a Heal Beacon at double fire rate; P3.6 heat is in (after damage is tamed); P3.10 champion kits are cosmetic and only the tournament grand prize gives one; P3.12 three colour channels per piece (four in a scheme was my reading: the user said "three color channels overall is fine": **three in all**); P3.11 the tool is a desktop app (egui); waves 1 to 5 stay at one enemy; story scenes may be as long as they need; the retail run uses every feature that is not debug or cheat.

| Task | Question | My recommendation |
| --- | --- | --- |
| P1.4 | The story's full cutscenes now play in the 5 s breather and hold the next wave until they end or are skipped (Esc). Is that what you want for every beat, or should some beats wait for the garage? | Keep: all beats play in the breather. |
| P3.1 | Act one's 15 waves and the boss. | Draft from the story beats and the boss rules above; review together. |
| P3.5 | The missile design (the rack's seeking or area modes and the overcharge are in; the wider rethink is open). | Choose after P2.1's numbers. |
| P4.4 | The nine open questions in `docs/CHAMPIONSHIPS.md`. | See that file. |

## 8. Hand-back format (every agent ends with this)

```
TASK: P<x>.<y> <name>
STATUS: done | partly done | blocked (why)
CHANGED: files and what changed, one line each
EVIDENCE: test counts (cargo test --release --workspace), validate step result, screenshots looked at (paths), A/B numbers if perf-sensitive
PUSHED: commit hash on origin/main (or "not pushed" and why)
NOT VERIFIED: what nobody has seen or heard yet (for example "how it sounds", "how it feels to play")
QUESTIONS: any USER DECISION reached, with the options and a recommendation
NEXT: the next task in order, and anything you noticed for later
```

### Handoff, 2026-11-26 (afternoon)
**Done and pushed:**
- **Vehicles and power-ups** (`--vehicles`, `--powerups`; both in the two all-systems shortcuts): tanks, gunships and fighter-bombers with a
  warning line, boss squadrons, six power-ups held for a five-wave block (G uses, 5 selects), drops with a pity timer, HUD slots and sounds.
- **The research report's 25 items**, at least in part:
  - the new lighting model (ambient, wrap, rim, top lift);
  - hit flash, camera shake, contact shadows, hit-stop;
  - death bursts, rubble and scorches;
  - the post chain (bloom, tilt-shift, FXAA, grade, vignette, grain);
  - the hurt overlay, fair cloaks, the hit marker;
  - boss telegraphs, the wave tally, the boss bar and card;
  - the sub layer and kill sting, damage numbers, camera bob and landing dip;
  - enemy radio chatter, the death screen, cutscene timing, menu motion;
  - baked AO and edge highlights.
- **Settings:** SCREEN SHAKE, DAMAGE NUMBERS, BLOOM AND TILT-SHIFT. **Flags:** `--shake`, `--no-numbers`, `--no-post`, `--tilt`, `--bloom`.
- **Feature table** toward Steam: `docs/FEATURE_TABLE.md`.
- The game bench hash changed on purpose (fair cloaks): `41397d527b70f550`.

**Not yet seen on screen** (the user was watching a movie: no windows):
- The post chain, the lighting and the shadows. Check with screenshots first.
- If anything looks wrong, `--no-post` or the Settings switch takes the post chain off.

**Partial, from the report:**
- no crate reveal or choice of three (14);
- no low-angle boss intro camera (15);
- no War Room level pips (19);
- no GPU timer queries (7).

**The AI learns the player (C2), first cut, pushed:**
- **What it does:** the sim counts habits (`world_habits.rs`); the director keeps `profile` in `learned.json` (`pixbots_director::profile`). Lessons
  go to each wave's enemies (`enemies::apply_lessons`): range, aim lead, chasing when you're hurt. A toast and the War Room show them.
- **Measured** with `pixbots --kpi-learn 5 --kpi-waves 6` (headless):
  - The learning works: run 1 learns "near" (the autopilot fights inside 60 m), and wave 1 of every later run uses it.
  - Wave-1 damage stays at 0: the starter beats the lone wave-1 bot untouched. The run mean rises only from 0.00 to 0.01.
  - So the counters are real but weak against this AI: they change range and aim, and the bots are simple.
- **Next for C2:** stronger counters (flanking from the side you favour, focus fire when you close in, build choices), a wave-1 test that is
  not trivially won, and the War Room dossier with level pips.

**Next:** the screenshots; then strengthen C2; then the feature table's next five steps.

### Handoff, 2026-11-26 (evening): C2 counters, and an aim bug that broke every bench
- **Found:** the enemy AI aimed with full-size heights (chest 12 m, target middle 10 m) on 0.43-scale bots. Its aim rays started at the real
  chest and ran out at hip height, often between the legs, so its guns converged 120-170 m out and the wide-set barrels crossed behind
  a target 40 m away. Up close, both sides of the bench mostly missed.
  - **Every earlier KPI number was a stalemate:** the old `--kpi-bench` had 7 of 10 waves time out at 120 s, with median enemy life 120 s.
    Now waves clear in a median 12-16 s. Any C1 balance conclusions from before this need redoing.
  - **Fix:** the AI aims from its scaled chest at the target's real torso middle (`MechState.aim_y`, from `Body::torso_middle`).
- **Green early aim (new):** enemy aim error is 2.5x on wave 1, easing to its own by wave 10 (`green_aim`). Even so, a brawling autopilot
  can die to a wave-2 pyro on some seeds (seed 8). That's a fair matchup, but the human playtest should check that early waves feel right.
- **New counters:**
  - mirror: strafe the way the target slides; from the lesson "mirror", strength 0.6;
  - focus fire: when the target is within 70 m of a teammate, stop pausing and push in; from the lesson "brawl".
- **Benches:**
  - `--kpi-learn N` now pairs each learned run with a no-learning control on the same seed.
  - `--kpi-counters` forces each counter onto every enemy (seeds = `--kpi-learn N`).
  - `--seed` seeds `--kpi-bench`.
  - `KPI_DEBUG=1` prints aim rays, hit pitches and hits.
- **Measured** (8 seeds, 20 waves, starter autopilot), by waves survived:
  - none 5.9;
  - mirror 1.0 gives 4.2, mirror 0.6 gives 4.8;
  - range, lead, chase and focus are all within noise (about ±1 wave). Lead is useless at brawling range because shots are fast. Focus can't
    matter while early waves send one bot at a time.
  - Learning against paired control: 5.9 vs 6.0 waves survived. **Still no measurable effect.**
- **Why:** the director ranks lessons by how sure it is of a habit, not by whether the counter works, and rarely fields mirror.
- **Next for C2:** an efficacy-weighted choice (a bandit). Track damage dealt per lesson when fielded vs not, and prefer counters that hurt
  this player. Multi-bot early waves so focus fire can matter. The War Room level pips.
- **Correction:** the `[learn] mean:` line had learned and control swapped (an unzip in the wrong order). The per-run lines were right.
  Read correctly, the 8-seed result above was learned 6.0 vs control 5.9 waves.

### Later the same evening: the director learns which counters work on you
- **Pressure:** each wave scores the deepest the player's body fell (`WaveTelemetry.worst`), plus 0.5 for dying. This is compared with the
  usual for that stage of a run (`usual`, in 5-wave stages). The difference is credited to the lessons fielded (`PlayerProfile.worth`,
  slowly fading).
- **Choice:** an upper-confidence bandit (`ranked`): proven effect plus `EXPLORE` × sqrt(ln N / tries), one lesson per kind of tweak.
  Deterministic.
- **Probes:** after 3 waves, counters no habit called for are tried too (mirror, focus, chase, close in), at 25% confidence. So a player
  with no strong habit still teaches it something. The out-learning penalty now only lowers the confidence shown; it no longer deletes
  lessons.
- **Levels 1-3** (`level`, `escalate`): a counter that has worked is played harder (mirror +0.15 a level, focus +20 m, chase +0.08), capped
  by difficulty (Easy 1, Medium 2, Hard and up 3). The War Room shows each lesson on two lines with `LEVEL ++-` or `STILL TESTING`.
- **Bench:** `--kpi-learn` prints the paired difference (learned minus control, same seed) with a standard error, and what the director
  knows after each run.
- **Measured** (32 seeds, 20 waves): +0.00 ± 0.34 waves survived (+0.25 in the second half). **Still no effect.**
  - Each counter's true effect is a few hundredths of pressure a wave, far below the wave-to-wave noise, so the bandit can't separate them.
  - The bench player mostly dies to particular matchups (a wave-2 pyro, say) that no behaviour tweak touches.
- **Conclusion:** the machinery is in place, but behaviour tweaks are too weak a lever. The next lever is **composition**: choosing which
  enemy builds and roles to send against how you fight (C4 build evolution; the pool already scores squads). That, and stronger
  behaviours (flank routes, squad timing), are what can make learning measurable.

### Later still: composition is the lever, and learning is now measurable (C2 acceptance met on the bench)
- **Found:** the learning bench never planned waves. Without a plan the sim picked enemies itself, so the director's fitness pool, which
  the game does use (War Room `plan_for`, saved in `learned.json`), was never tested.
  - The bench now plans every wave through `Director::next_wave`, with the game's role-unlock rule.
  - The control is a fresh director each run (one that has never met the player), so each pair measures what remembering the player across
    runs adds. That's the binding requirement.
- **Exploitation by difficulty** (`exploit_for`, `WaveContext.exploit`): the pool weights are raised to 0.4 on Easy, 1.0 on Medium, 1.3 on
  Hard and 1.7 on the top difficulty.
- **The radio says it:** the first time a wave sends a role scoring at least 180 (100 typical) on 3 or more trials, the enemy radio says so.
  For example: "THE PYROS COOKED THEM LAST TIME. SEND THE PYROS. (3.0X AS HARD ON YOU AS USUAL)" (`Chatter::proven_role`).
- **Measured** (64 seeds, 20 waves, starter brawler autopilot), waves survived, remembered minus fresh director, all runs and second half:

  | Difficulty | All runs | Second half |
  |---|---|---|
  | Easy (0.35 exploit) | +0.16 ± 0.45 | −0.28 |
  | Medium | −1.38 ± 0.49 | −2.28 ± 0.60 |
  | Hard | −1.41 ± 0.48 | −2.75 ± 0.60 |
  | Why | −2.20 ± 0.38 | −2.94 ± 0.56 |

  - The Easy row was measured at 0.35, before Easy became 0.4.
  - The pool learned that pyros wreck this brawler (scores 250-400) and that gunners do nothing to it (0). Waves stay mixed, not pyro spam.
- **Caveats:**
  - The autopilot never adapts. A human who changes build or style should out-learn it, because the pool's scores are moving averages.
  - Whether about two waves fewer on Medium is fun or cruel needs a human playtest.
- **Other styles** (`--kpi-style brawler|kiter|sniper`), 64 seeds on Medium:
  - kiter −2.67 ± 0.50 (it learned that pyros pressure it);
  - sniper −0.17 ± 1.04: no effect yet, although the pool correctly learned that rangers are what hurt it (scores 140-155).
  - So the learning works on two of three styles.
- **Next for C2/C4:**
  - build evolution: mutate enemy builds toward what hurts you, not only pick among five roles. That's the likely fix for snipers: faster
    flankers, or longer-range rangers.
  - stronger behaviours: flank routes, squad timing.
  - a human playtest of the Medium curve.

### Roadmap: naval tables and a fleet (the user, 2026-11-27)
The user asked: "Is there a beach table, or an island table? If so, could a carrier (spawns aircraft), a battleship, a destroyer, a cruiser and a
frigate be added?"

- **Today:**
  - Desert has a "Beach" variant and Wetland has "Islands" (`recipes.rs`). Their water is shallow-water area pieces (`art::SHALLOWS`), rough
    ground that bots wade through.
  - There is no deep water, so there is nowhere a ship could sail. That is why this is on the roadmap rather than built.
- **Plan, smallest first:**
  1. **Deep water (S-M).** A new terrain class that blocks walkers and is drawn as a darker, moving surface. It's navigable only by ships, and
     the nav grid gets a water layer. A new table family, "Coast": an island chain on a blue bath-mat sea, with a beach where the bots fight.
  2. **Ships as vehicles (M).** `VehicleKind` gains Frigate, Destroyer, Cruiser, Battleship and Carrier. They move only on water and turn
     slowly, and their guns fire at the beach from range (the bombardment arc reuses the mortar code). Hit points, as shares of the wave's
     reference, rise from frigate to battleship. The armour faces the side.
  3. **The carrier (S on top of 2).** It launches helicopters and fighter-bombers from its deck every N seconds, using the existing vehicle
     spawns. Sinking it stops the launches: the boss-like target of a naval wave.
  4. **Models (M).** Five voxel hulls in `vehiclemodels.rs`, with deck guns that turn, a wake, and a smoke trail when hurt. Check them with
     `--lineup vehicles`.
  5. **Waves (S).** On Coast tables, naval squadrons come in from the sea edge. A boss wave there is a carrier group. Player-side ships could
     come as a power-up ("a destroyer escort"), like the bomber run.
- **Proof:** a scenario on a Coast table, with screenshots, showing the carrier launching aircraft and a frigate stopped by the shore. Sim tests:
  ships never leave water; the carrier's launches stop when it sinks.

**Done the same day (the user: "water maps are a priority"):**
- **Step 1:** deep water as a terrain class and the Coast table. It's in act one at waves 11-15.
- **Step 2:** ships (frigate, destroyer, cruiser, battleship) that only sail on water and shell the beach.
- **Step 3:** the carrier, launching gunships and fighter-bombers until sunk.
- **Step 4:** models for all five.
- **Step 5:** each coast wave brings a bigger flotilla, ending with a carrier group.

**Still open:**
- A player-side destroyer escort power-up.
- Animated waves.
- Ships in the `--lineup vehicles` studio.
- The scale-cue pencils that lie across the water.

### From the user's first playtest with everything on (2026-11-27)
The user's report: "I got all my weapons blown off and couldn't fight back! I may need a melee option... my limbs respawned (which might need
to not be a thing later) but my weapons still weren't firing, it was on round 3, medium, no flags... could be heat."

- **Heat** is off by default again (`--heat` turns it on). Not proven as the cause: a test of the starter bot with both arms blown off fires
  normally with heat on or off (its guns hang on the torso). Next time, look for the "OVERHEAT: GUNS VENTING" toast.
- **To do: a melee option** (a shove or a punch with the arms, or a ram) so a disarmed bot can still fight back. Design question for the user.
- **To review: limb regrowth.** Lost arms and legs come back by themselves after 20 s (`LIMB_REBOOT_TICKS`). The user isn't sure it should.
- **Noticed in the log:** wave 3's enemies hit at about 7,900 a volley while the player's guns, after soft damage, hit at 3,948. Early waves
  may be too hard with soft damage and power scaling on by default; a balance check is due.
- **Splitters (done):** every kill has its own chance to shed one (8%, +0.2% a wave, up to 30%); rarity climbs with the wave (uncommon from 20,
  rare 50, legendary 100, mythic 150); bosses always shed one a step finer; vehicles drop them, ships most, battleships and carriers always.
- **To do (build evolution, C4):** enemy designs should carry more and finer Splitters as the waves rise. They are what make the meanest
  builds, and enemies that use them will drop them naturally.
- **The user:** "holy hell is it hard to shoot down a gunship (this is a good thing)". Keep gunships tough.
- **Phantom buildings (fixed):** the theme dressed the old pillar lattice even on generated tables, so houses, towers and trees stood where
  nothing was (in the sea on the coast) and shots passed through them. Now only a real lattice is dressed.
- **Way-out markers (fixed):** they are moved to the nearest walkable ground, so never into the sea or inside a piece.
- **The user:** "Carriers are MEAN! that is fine, but my goodness." Keep them; watch them in the balance pass.
- **To do:** the cloak is not self-explaining (the user didn't know how to use it). A first-time tip, or a line in the garage when a
  Cloak Generator is placed.
- **Vortex and lightning (2026-11-27, the user):** a vortex pulse is systemic (shared by every living cube, 1.5x the old single-cube hit);
  bots and vehicles it drags together hurt each other on the struck cubes only (never systemic), and it drags non-naval vehicles too;
  lightning arcs through every cube of the bot it strikes (all the jumps together 2.5 strikes' worth, was about 1.8). Balance: watch both.
- **Black hole look:** no swirl; the area is squeezed toward the point; nothing in front of it is bent, and the player's own bot is never
  bent by a distortion it is not inside. The vortex mesh is a small core now (it was a box bigger than a bot).
- **Vehicles as targets (2026-11-27, the user):** seeking missiles lock onto vehicles; stealthy ones (`VehicleKind::stealthy`, the bomber for
  now) are invisible to them but vampiric shots still chase them and lightning still bends onto them. To do: more stealthy kinds
  (a stealth gunship? a submarine?) and a look for them (a faint shimmer, no radar blip).
- **Found parts and selling (done 2026-11-27):** a found component stays yours once fitted (it was used up on fitting, so swapping away and
  back lost it: the user lost a Rare Farsight torso that way). Found parts sell from the parts browser (30/60/120/240/480 money by rarity,
  more if kitted); a worn part cannot be sold; the sale autosaves the run. To do: sell bought shop parts back (half price?).
- **Tile parity with Pixbots-G (the user, 2026-11-27: "every tile that is in -g should be in 3d"):** done for the tile list. G's tiles
  (scripts/tiles) against `loot::TILE_TYPES`: Cloak Generator, Heal Beacon, Elemental Infuser, Jammer Module and Status Resist had rules but
  were missing from the list (so they never dropped and the debug menu could not give them): added. G's Reverse Accumulator is the Chopper.
  The Smoke Grenade had no rules: ported (`smoke.rs` in sim and build; Ctrl drops a cloud when full; inside it foes see you only within
  14 m and hits do half, blasts and vortex wringing excepted; rarity and energy set refill, radius and linger; drawn as a haze in the final
  pass). Still to do: the tiles whose energy rules are stand-ins ("RULES NOT PORTED" in the garage inspector), and enemies popping smoke.
- **Three-hex tiles (done 2026-11-27):** the footprint comes from the tile type and its rotation (`model::footprint_cells`; no new save
  field): a Lance Mount is a line of three from its anchor, an Orbiting Array its anchor and two touching neighbours. The editor places,
  moves, turns (R, to the next way round that fits) and lifts them from any of their hexes; the flow maps all three hexes to the tile, and
  each output lists the faces fed. They arm at three fed faces (`shots::ARM_FACES`; G asked six). The Lance fires an instant beam through
  every enemy bot and vehicle in its line (6x the packet's shot, every 10 s); the Orbiting Array builds a dome (2026-11-28, the user's design): one small dull orb at a time at
  twice its fire rate, up to 40 on a slowly turning hemisphere; each is spent on an enemy it touches, a structure it brushes, or an enemy
  projectile it meets (destroying it; a shell bursts out there). On the model: a long beam barrel with a glowing emitter; a teal voxel sphere. The garage
  inspector says how many faces are fed. To tune: their damage and cooldowns, and G's lingering beam residue (not ported).
- **To fix later (the user, 2026-11-27):** the wave 35 cinematic stands everyone on top of everyone. Give each character a spot of their own
  on the stage, and pull the camera back (or frame by the group's bounds) so all of them are in shot.
- **Lore (the user, 2026-11-28):** parts sold to the shop are repacked by a special 3D printer and shelved with that vendor's other
  components; one that does not resell in time is bought back by its maker at the price Frank paid. Possible post-150 content: a shelf
  of the player's own resold parts, makers' buy-back visits, prices that move.
- **Lore (the user, 2026-11-28):** the bells hover over their wearers; nobody carries a bell. To do: check every cast figure reads that way
  (a visible gap and a glow or shadow under the bell, the wearer's body below it) and adjust the cast models and CAST.md.
- **Modtools:** a Reload files button re-reads everything from disk, keeping what is open (refused while a scene has unsaved changes).
- **Vehicle fights (2026-11-28, the user: slugging at a carrier with no idea how hurt it is was demoralising):** a bar over a hurt enemy
  vehicle, smoke under 60%, fire under 30%; it works worse as it is hurt (speed, turning, gun laying and reloading down to 55%); weak spots
  that pulse amber take 3x (`vehicle::weak_spots`: tank engine deck, gunship tail rotor and hub, bomber engine, warship bridge and funnel,
  carrier island and mast) with a big spark burst; ships are hit as three spheres along the hull (their bow and stern were not hittable).
- **Every tile has its rules (2026-11-28):** no tile falls back to a stand-in (a test checks every type at every rarity). Weak Mirror
  redirects like a Reflector; Passive Tap passes straight on and sends a full copy out a turnable second face (hex sim kind 23); Buffer
  Cell, Accumulator, Chopper and Reactive Plating pass energy on (the volley flow is unchanged by a delay; the Accumulator banks and the
  Chopper speeds the mount beside it in `shots`); Mythic Resonator is G's Sync; Phase Shifter and Status Resist store energy. In a fight
  (`utility.rs`): thrusters (pick-up, turning), actuators (top speed), Anchor (hold against an enemy vortex), Reactive Plating (answers a
  close hit), Phase Shifter (Mythic, fed: walk through pieces; inside them it drains every system: weapons, jets, shield, cloak, heals),
  Remediation Matrix (every status, 70% cap). Not ported: G's Mythic ramming schools (no ramming yet) and the Chopper's Mythic split fire.
- **Seven new tiles (2026-11-28, the user: "add them"):** Ram Plate (running into an enemy hurts it), Capacitor (the first volley of each wave
  hits several times as hard), Decoy Projector (a hologram the enemies chase and shoot; the AI sees the player at the decoy), Point-Defence
  Turret (shoots down enemy shots near the bot), Tractor Beam (Mythic only, the user: pulls the aimed-at enemy in; the Magnet already pulls
  loot), Overclock (a hot amplifier; runs heat up), Spotter Uplink (homing shots go for weak spots). `gadgets.rs` in build; tests.
- **Decisions (the user, 2026-11-28):** limb regrowth goes (a tabletop match never repairs a mech mid-game; it hurts the simulation's
  believability). Multiplayer, Counter-Strike style: players run the game servers; the user's small VPS runs only the central server browser (the
  lobby list); players can type in another browser's URL, so a mod group can run its own list. LAN too.
  Verdict Could. The road map with its dropdowns is the claude.ai doc "Pixbots-3D: road to a great game" (Pending section).
- **Miniature bases (2026-11-28):** a dark stepped disc with a side-coloured rim under every bot; tanks on bases, aircraft on clear flight
  stands, ships none. Three Settings switches (the user): your bot, enemy bots, vehicles.
- **Balance pass, part 1 (2026-11-28): the blast bug.** The KPI bench (starter build, systems on) died at wave 7 on every difficulty with
  no hit landing: a bot's explosive shell dealt its full damage to EVERY cube in reach (thousands from one shell); vehicle shells had
  been fixed on 27 Nov, bot blasts had not. Now every blast shares its damage among the cubes it reaches: a vehicle's 1x, any other
  `BLAST_TOTAL` 3x a bot; nuclear shells keep the full rule. Likely behind "weapons blown off on round 3" and the overpowered Siege.
  After (15 waves): easy and medium survive (damage taken under 0.07 a wave until 13, medium 0.30 at 14), hard dies at 14.
  `KPI_DEBUG=1` now logs big hits by source, the player's statuses and what is near at each integrity drop. Still to do in this pass:
  early waves are near-harmless to the autopilot (one enemy a wave in the bench); vortex and lightning totals; carriers; Lance and dome.
- **Enemy builds carry Splitters (2026-11-28, C4 in part):** from the second stock band (wave 15) each design may turn up to band/2
  (max 6) of its energised Reflectors into Splitters, rarity on the drop ladder (uncommon from 20, rare 50, legendary 100, mythic 150),
  each swap kept only if the simulator scores more weapon damage per second (two half shots beat one big one: heavier shots fire slower
  and damage is softened). About 2 s a roster, on the background roster thread. Auto-fill itself still does not place Splitters.
  The unupgraded starter build in the bench now dies at wave 16 on medium (it never loots or upgrades).
- **The arch-enemy (2026-11-28, renamed from "arch-enemy" at the user's request to stay clear of others' trademarks; road map "make the AI's learning visible"):** an enemy bot that costs the player a life gets a name (from the
  run seed) and returns three waves later, bigger, harder-hitting, shielded and announced; another life taken earns it a title and a
  stronger return; destroyed, it leaves a fine Splitter. In-run only for now (not saved, not across runs). The "THEY REMEMBER" toasts and
  ENEMY RADIO lines already said what the War Room learned. To do: show its name over it, keep it across runs.
- **No limb regrowth; a shove (2026-11-28, the user's decision):** lost arms and legs stay lost until a reboot or the garage; with every
  packet gun shot off, fire shoves the enemy in front (150 damage on the struck cubes, a knock back, every 0.7 s). Tests.
- **Gamepad (2026-11-28):** gilrs; the first pad drives the keyboard's actions (layout in `gamepad.rs` and the README); CI installs
  libudev-dev for it. Not tried with a real pad yet. To do: rebinding pad buttons, the garage and menus by pad.
- **Three small ones (2026-11-28):** bought shop parts sell back for half their cost (not while worn); enemies carry Smoke Grenades by
  role (`smoke_from_wave`: assassin 10, scout 12, jammer 18) and pop one when hurt below half, every 15 s at most; the stealthy bomber
  wears the cloak's heat-haze shroud.
- **Frank's side of the stage (2026-11-28):** the 24 rep scenes stood the rep on Frank's side, in front of him, hiding him; reps now visit
  from the customers' side (rep scenes and story scenes, e.g. wave 125's three sponsors). Anyone else on Frank's side past his spot
  (the radio, Tom, the trainer) steps back and to his left. Open: Tom has no story figure of his own (a plain stand-in shows), and the
  bells-hover-over-wearers lore needs the user's picture of the wearer before the shared figure body changes.
- **Cover and peek (2026-11-28, docs/AI_DISCUSSION.md answers 6, 7, 13):** a stance by range (aggressive at 40 m or less never covers;
  defensive at 150 m or more, or any bot below half; the rest cautious); a non-aggressive bot looks for cover about once a second
  (staggered): a solid piece at least chest-high within 90 m whose far side hides it from its target; there it hides (aiming, not firing)
  and peeks out sideways to fire, in turn (defensive bots hide longer). A game system: `--cover`, on in the game, off in the benches (the
  game bench hash would change otherwise); in system_flags.txt and both all-systems shortcuts. Still to do: squad tactics that use it
  (one pins while one flanks), and only some kinds of piece counting as cover.
- **Decisions (the user, 2026-11-28, later):** the bells hovering over their wearers is lore only (no change to the figures). "Nemesis"
  is renamed "arch-enemy" everywhere (no stepping on anyone's intellectual property). Nukes stay busted (a nuclear shell still hits every
  cube in reach in full) and rare: only a Legendary or Mythic tile can make energy nuclear (`flow::nuclear_allowed`; a lower tile set to
  it makes kinetic, and the element picker skips it). Roadmap: with LAN, bigger maps and capture the flag.
- **G's Mythic extras (2026-11-28):** the Lance's residue (its line burns for 6 s, 60% of the beam in all, drawn as a faint seam); a Mythic
  Chopper splits the mount beside it into 2, 4, 8 or 16 shots (N; the same total); a Mythic Actuator rams with or without a Ram Plate
  in G's styles (N: velocity faster and softer, ember slower and burning, balanced a big knock back). Tests.
- **The coast (2026-11-28):** the sea moves (pale crests drift across every water tile); on a coast the Gunship power-up also brings a
  friendly escort frigate on the nearest water, gone when the power-up ends. Test.
- **Squad tactics on cover (2026-11-28):** with `--cover` on, a squad of two or more pins and flanks: its first living bot holds cover and
  peeks often; the rest swing a quarter turn round the target from the pinner's line (alternating sides) at their own range, then fight
  in the open. Per-bot squad membership is kept outside the hash. Test.

- **Which pieces count as cover (2026-11-28):** on terrain tables a bot hides only behind Cover pieces (liked best), blockers, then
  destructibles (liked least, they break); never behind spawners or the sea. Test.
- **More stealthy vehicles (2026-11-28):** `Vehicle.stealth`, a low-observable build of any kind: every other gunship from wave 40, a
  fleet's first frigate from wave 50, a group's first tank from wave 60 (`stealth_build`). Seekers skip them, they shimmer. Tests.
- **P4.3 the per-run draft (2026-11-28):** `--draft`, a game system (on in the game, in both all-systems shortcuts): at each wave cleared
  three different non-plumbing tiles at the wave's rarity band (the Splitter bands, plus the usual step up; a Tractor Beam only at Mythic)
  are shown as cards on the table; 1, 2 or 3 keeps one into the haul. An unpicked offer waits. The daily run's offers are shared, others
  salted per run. Scenario step `draft N`. Not done: the per-league loadout budget. Test; checked on screen.

- **P4.7 the garage background, partly (2026-11-28):** the flat screen's veil is 50%, the hexes about 40%, and the camera frames the bot
  large behind the grid, turning slowly (`View::Garage { flat }`). Not done: the flattened 3D plates as a middle layer. Checked on screen.
- **P4.1 cruel evolution, first part (2026-11-28):** `pixbots_director::genes`: a pool of 10 squad genomes (approach bearing relative to
  the player's facing, a range factor, a spread factor), scored after each wave by their squad's par-normalised damage per second alive,
  bred every wave (the worst proven one replaced by a blended, mutated child of two tournament-picked parents; bearings blend the short way
  round). Saved in learned.json, shown on the pressure tab. `--evolve`, a game system (in the flags list and both shortcuts); the benches
  and the KPI bench keep it off, so the hashes stand. Not done: genes for role mix, burst timing and target priority; evolved bosses (P4.2).
- **P4.2 evolved bosses (2026-11-28):** `pixbots_director::bosses`: each boss move's damage to the player per use (a summon's scouts count
  for it) is learned across fights; the plan carries a weight per move and a pace (0.6 to 1.0 of the idle, quicker after a fight that did
  less than usual); the tell stays one second. Credited in `WaveTelemetry.boss_moves`; behind `--evolve`. Tests.
- **P4.10 enemies use fire groups: not needed as written.** Every enemy mount sits in group 1, so enemies already fire all their weapons.

- **Reviewed by the user (2026-11-28):** the War Room evolution lines, draft cards, garage background, stealth shimmer and Lance residue
  all look good. Road map: the draft cards want art eventually (a picture of each tile on its card).
- **Answers (the user, 2026-11-28):** power scaling is enough for the normal game; a **point buy for masochism** (built: the sixth
  step ON A BUDGET, `pixbots_build::budget`: Common 1 to Mythic 16 points a tile, 30 points at wave 1 and 2 more a wave, so the starter
  (22) fits and a full Mythic bot (224) waits until about wave 100; the garage refuses a change past it and shows POINTS N OF M).
  Tournaments get a **displacement budget** (numbers to propose); the **Mythic arena** is a different skybox, larger tables and more
  elaborate maps; **friendly standings tables** are a garage-started side game where earned opponents scrimmage with you. The rest
  is in `docs/CHAMPIONSHIPS.md`.
- **Training, the optional tutorial (the user, 2026-11-28/29: "a much deeper optional tutorial"; Frank first, then peer learning; offer
  once in a run and never interrupt; small rewards; "Grog should teach about the lance when it shows up"):** `training.rs` and
  `config/training/lessons.json` (moddable): 7 chapters, 23 lessons; each is a relaunch with `--lesson ID` (its switches spliced in,
  no story, no run save, no War Room learning, no wave pay), a teacher's panel (left on the table, right in the garage), 17 checkable
  goal kinds, Enter for the next lesson, QUIT back to the list (`--training`). Chapter rewards in paint money (100 to 200). First-time
  offers in runs for vehicles, status effects, the draft, smoke, loot and the Lance (Grog). Progress in `<data>/training.txt`. Checked by
  script: walk, torso, jets, shoot, groups (after moving a gun to group 2), modes, draft, lance. Not script-checked: the puzzles, smoke,
  status, weak spots, pickup, War Room (their signals are the game's own). Road map: more lessons (vehicles of each kind, heat, lives,
  selling, paint, tournaments, masochism) and voice for the peers.

- **Playtest fixes (the user, 2026-11-29):** (1) early bots dodged too much, predictably: in the game they strafe at 30% on wave 1 rising
  to full by wave 11 and change side at irregular moments (`gentle_start`, `AiParams.irregular`); (2) vampiric seeking missiles hit a
  small dodging bot 1 to 2 times in 10 (measured): homing shots now lead their target and seekers turn twice as hard, 8 to 10 in 10
  (`homing_lead`, test `seekers_lead_and_turn_hard_enough_to_hit_a_small_dodging_bot`); (3) the Lance's beam was bent by the way its
  energy entered it, so it missed the crosshair: it now fires exactly where you aim (it was already instant); (4) no Heavyweights house
  rule before wave 6. All game-only switches; the benches keep their hashes. Tests.
- **Guns stopped firing (the user, 2026-11-29, wave 9, mouse only, plain launch):** not reproduced in the sim (the user's own build
  fires after every reboot, heat or not; test `the_guns_fire_after_every_reboot`). The log ended in a run of "released / captured":
  a click that retook the mouse was swallowed, and a focus loss echoing the grab released it again, so no click reached the trigger.
  Fixed both (the retaking click fires; a focus loss within 0.5 s of a grab is ignored). A guns-silent diagnostic logs the sim's and
  app's state if fire is held 2 s with nothing going out. Also F11 fullscreen (remembered), `--fullscreen`.
- **Road map, parked (the user, 2026-11-29): Android.** "I want to be able to play on my phone." Not started. When it comes up: winit and
  glow already run on Android (GLES 3), so the work is touch controls (twin sticks, fire and garage gestures), the HUD and garage at phone
  size, packaging (cargo-apk or xbuild), and performance on a phone GPU.
- **Routing tiles rework (the user, 2026-11-29; notes for later, not started).**
  - **Reflector:** stays as it is: it turns packets relative to the side they came in on (`hexgrid_sim` kind 3: out = entry + 3 +
    rotation), so packets from different sides scatter different ways. The user likes this.
  - **Weak Mirror:** today a copy of the Reflector (`flow.rs`: "redirects exactly as a Reflector does"). Wanted: one **input** face and
    one **output** face. Only energy that enters on the input side goes out the output; every other stream passes through it untouched,
    as if the tile were not there.
  - **Directional Conduit:** today it passes a packet straight on, and as a valve it drops anything not entering on its forward face
    (kind 4). Wanted: it **gathers energy from every side and sends it all out the one exit face** it is set to.
  - **Resonator, and "offset" energy:** to think through with the user before building. The aim: get mixed effects from a second stream
    (its element, its bonuses) without diverting a power stream into it. Today the Resonator is kind 18 (a baseline boost plus a
    remnant boost) and, at Mythic, kind 19 (Resonator Sync: a non-raw packet through one path leaves a residue the other two paths pick
    up for three passes), which is the closest thing to it.
  - **Elemental Infuser:** to revisit, and the user wants a specific understanding of it first. Today (`hexgrid_sim` kind 5, numbers in
    `config/tables/tiles.json`): the packet always goes straight through (rotation does nothing); a share of its **raw** energy turns into
    the infuser's element (40% at Common, +15% a rarity step, +5% a level, capped at 100%: a Mythic converts all of it); then a flat amount
    of that element is added (2 at Common, x1.5 per rarity step, +10% a level), so it matters most on a small stream; energy that already
    has an element is untouched, so a second infuser of another element adds little; set to raw it is a plain pipe.
    **Decided (the user, 2026-11-29): the Mythic infuser gets five settings** (N cycles them in the garage, like the other Mythic modes),
    converting into its element: setting 1: 20% of raw, 0% of every other element; 2: 40% / 0%; 3: 60% / 20%; 4: 80% / 40%;
    5: 100% / 60%. The other elements are converted into the infuser's (confirmed); the flat bonus stays as it is. **Built 2026-11-29**
    (`flow::MYTHIC_INFUSION`, `TileDesc.infuse_other`; mode 0 is setting 5, so the Mythic test build now makes four nuclear shots).
  - Every change to these needs the garage's face ticks and tooltips, the codex text, the README tile table and the routing puzzles
    re-checked (`puzzle.rs` solves them with the rules; the shipped puzzles must stay solvable).
- **Road map, a big one (the user, 2026-11-29; not started): build your own bot, block by block, in 3D.** From wave 100, with the
  **expert kit**, the player can assemble a bot's body from cubes in 3D, and what they build becomes the hex grids they route energy on
  (the geometry decides each part's hex field: its size, its shape, where its links and sinks can go). At the same point the other kids
  and shop regulars get the same ability, so their bots change too. The aim is to let players min-max their bot's geometry from scratch.
  To design with the user before building: the editor (a 3D cube placer in the garage, symmetry, undo, copy a limb), how cubes map to
  hexes (per part: a footprint or a projection; what counts as a hex), limits (a displacement or cube budget by rarity and league; ties
  in with the tournaments' displacement budget), mass, mobility and hit boxes from the shape (the sim already builds bodies from cubes:
  `BodySpec`), save and share format, how the AI designs the denizens' bots (the procedural generator, P2.13), and balance guards so a
  degenerate shape (one hex wide, all armour) does not break the game.
- **2026-11-29, more:** sell one haul tile for scrap (SELL ONE, Delete); links, returns and the energy intake are scrap when picked up
  (`loot::is_plumbing`); the wave-20 influencer drew her old phone-over-the-face model because `config/characters/influencer/figure.json`
  (exported 26 Nov) overrides the code: re-exported (`pixbots --export-cast` after deleting the stale file). **Watch for this:** a change
  to a character's drawing in `cast.rs` does nothing while its figure file exists; re-export that one character after such a change.
- **Figure fingerprints (the user said yes, 2026-11-29):** exported figures carry `_from_code` (`figure::Figure::fingerprint`); an
  unedited export whose code drawing changed gives way to the code (`cast::figure_mesh`, logged); edited or modtools-saved files win.
  `pixbots --export-cast --refresh` re-exports only unedited files; all 48 cast figures stamped. Tests for the rule and a guard against
  shipping a stale unedited export. The Resonator design talk waits for the user.

- **Resonator and Buffer Cell (2026-11-29):** found by tracing for the user: the Mythic Resonator's Sync handed out procs that nothing
  outside the energy sim read, so its ability did nothing in 3D. Fixed: procs ride the output (`Output.procs`), the mount
  (`MountSpec.procs`) and each shot (`Shot.procs`), and a hit leaves each proc element's status at half strength (`PROC_STRENGTH`, G's
  0.5). The Buffer Cell was a plain pipe ("not worth the space", the user); now it holds energy one step (`hexgrid_sim` kind 24,
  `Packet.wait`), so it sets which stream reaches a Resonator first (the regular Resonator's echo and big boost go to whoever comes
  second). Measured, not yet decided by the user: the regular Resonator's crossing boost is large (x2.45 Common, x5.35 Legendary for
  every stream after the first, and the echo is free energy). `sync_adjustment` (G's random ±1/±2 step trait) changes a counter nothing
  reads in 3D; left alone. Tests for all three.
- **The Resonator's echo costs its stream (the user, 2026-11-29):** each stream through gives up the 15% of its elements it leaves as the
  echo (`hexgrid_sim::RESONATOR_ECHO`; G copied it for free). The boost for later streams is unchanged. Three streams of 10 at Common now
  come out at 9.8, 23.7 and 27.8 (were 11.5, 27.9, 32.7); at Legendary 12.3, 53.4, 79.7 (were 14.5, 62.8, 93.8). Test.
- **Routing tiles, built (2026-11-29):** the Weak Mirror has one input face (rotation) and one output face (`faces[0]`, keys 1-6); only
  energy entering the input turns, every other stream passes straight through (`hexgrid_sim` kind 25). The Directional Conduit GATHERS:
  energy from every side goes out its exit (rotation; kind 26); N switches it to PIPE (kind 4, the old behaviour), and conduits saved
  before today (the five enemy designs, players' bots) load as pipes, so nothing already built breaks. **Save bug found and fixed:** a
  tile's mode was only written for mounts and racks and clamped to 0-1 on load, so Mythic Chopper splits, Actuator ram styles and
  infuser settings were lost on every save. Tests. **The Resonator stays overpowered** (the user: a reward for complicated streams).
- **Tournament displacement budget, the user's rule (2026-11-29):** every part at the league's rarity plus the torso one rarity higher.
  **The Mythic arena:** closed mazes, larger but less frequent cover, and multi-level terrain first ("land on a building"). See
  `docs/CHAMPIONSHIPS.md`.

- **Modtools (2026-11-29):** the figure editor says whether a figure is an unedited export (a newer game drawing wins) or edited (the
  file wins), with **Refresh from the game** for unedited ones (runs `pixbots --export-cast --refresh --only ID`); the Scenes tab has
  **Regenerate story scenes** (runs `tools/story_scenes.py` and `tools/rep_scenes.py`; scenes edited in the modtools are kept). New
  cinematics were already made in the Events tab and edited in the Scenes tab; they render live in the game, so edited figures show
  in every scene with no regenerating.
- **Training lessons checked (2026-11-29):** 22 of 23 pass by script (`tools/check_lessons.sh`); weak spots needs a person. Real bugs
  found and fixed: the garage, energy, elements, smoke and Lance lessons now use the starter bot (the default Testbed has a full torso
  and no infusers, so the elements lesson could not be done); lessons that do not ask for enemies are quiet (`World::quiet_lesson`: the
  enemy bots stand down and the wave never ends, so killing one no longer opens the garage mid-lesson or sends the vehicles home); the
  haul lesson lays three tiles ahead (`World::place_pickup`; its loot demo needed three enemies and opened a debug panel). The laptop
  throttles itself when hot (kidle_inject): checks then time out; rerun them when it is quiet.
- **Tournament displacement budget, built (2026-11-29):** see `docs/CHAMPIONSHIPS.md` item 4. Checked in the game with
  `--championship 1` (the Mythic testbed is saddled with the spares, displacement 8 of 8, and the bracket opens). Not checked in play:
  the player's own bot coming back at the tournament's end. Note: scripted runs never get tournaments (they count as screenshot runs);
  use `--championship N` (N is the tournament's number, wave 25 x N).
- **Displacement revised (the user, 2026-11-29):** physical volume, not rarity classes; the spares are bare and the player builds them out
  with copies of their own tiles (back afterwards). See `docs/CHAMPIONSHIPS.md` item 4. Checked in the game (`--championship 1 --build
  config/builds/heartwood_testbed.json`): saddled, the garage with the tiles in the haul, then the bracket. Not checked in play: the
  return at the tournament's end.

- **Every maker's rarer part is bigger (the user, 2026-11-29, per maker):** `partgen::generate` builds each rarity on the one below
  (its hexes kept, never past a torso link) and adds a hex at a time until the part is bigger in cubes than the rarity below (the chest
  fill follows the shape, so more hexes did not always mean more cubes: an Aegis torso went 50 to 41). Results cached; one shared
  measure (`partgen::volume_of`, a limb on the stock torso: alone it took 120 ms). Checked over every slot, maker and six seeds (ignored
  test `every_makers_rarer_part_is_bigger`). The displacement table re-measured.
- **Next (the user, 2026-11-29): build it yourself from blocks, then LAN.** Decided: every block is a hex; built by part (mix with stock
  and found parts); a built part's rarity comes from its size, capped by the DIY kit unlocked (Rare at wave 100, the expert kit;
  Legendary at 200; Mythic at 250); Mythic stock parts still arrive before 250; a 3D builder, then the part's 2D grid in the garage; the
  shop's kids get it at 100 too; a save at wave 105 for the user. After that, LAN with game servers, clients and a lobby server, where
  server runners set league and displacement budgets.

- **Built 2026-11-29: build it yourself.** `pixbots_build::diy` (kits by wave, seed plumbing blocks, `make`: one hex per block, hexes laid
  first along lines joining the centre to every plumbing hex and sink, then ring by ring; rarity from the displacement table's bands,
  capped by the kit; `grow`/`built_like` for the regulars). `Part::blocks` (saved as `diy_blocks`); the layout draws a built part exactly
  as its blocks (no fills, stretch or ornaments). The builder screen is `pixbots_app::builder` (place, remove with a no-split rule counted
  from any plumbing block, mirror, orbit, readout; Enter fits, old tiles to the haul). A toast announces each kit. Tournament regulars get
  one hand-built head or backpack from wave 100 (`tournament::handbuilt`). Scenario steps `diy`, `diygrow N`, `diydone`. The user's save
  `wave105-diy` (their wave-39 bot and stash, moved to wave 105) is in their saves folder and is the newest, so Continue opens it.

- **Built 2026-11-29 (night, the user asleep): LAN, first version.** `pixbots_net`: lockstep with the server keeping time (clients send one
  command a tick; the server queues them, one a tick per player, holds the last without its turn when none waits, merges overflow so no
  aim is lost); the server runs the world too (authoritative hashes every 60 ticks, desyncs reported; the winner); seats checked against
  the league (parts) and the displacement budget, optional tile cap; protocol version and a sim fingerprint (the hash of a short scripted
  match, so tables and mods are covered); lobby server (register every 15 s, forgotten after 45 s, 8 a address); UDP discovery.
  Found on the way: the headless server ran with the built-in tables while the game loads `config/tables` (fingerprints differed; the
  headless commands now start after the tables and mods are in), and the game's own frame code changes its world (pauses, garage), so a
  match's world lives inside the LAN session and only it is ticked. Each client draws its own bot first (a snapshot remap, visual only).
  Not yet: a server browser and Host button in the menus (it is all command line), co-op waves, the single-player systems that are world
  wide (shield, cloak, gadgets, drones) for LAN players, paint and kits of the other players (done the same night: they travel with the bot, protocol version 2).

- **Built 2026-11-30: the Mythic arena** (the user: "Mythic arenas"). Family `Arena` (its own recipe, not a palette; never in the wave
  rotation), room `Arena`, five pieces (building, tier, step, maze wall, shield wall), walkable tops in the sim (only those pieces, so
  every other table and the bench hashes are unchanged; tests: walk up the stairs and fall off the far edge, jet onto a roof and stay,
  the maze closed and the table connected), the larger table (2 x 1, restored after). Mythic league and Grand tournaments use it.
- **Arena AI (2026-11-30):** a bot whose target is on a roof above it goes after it (`World::climb`): with jets it drives at the target
  and burns until over the roof; without, it walks to the foot of the building's nearest stairs and up them (a second tier has no
  stairs: it shoots up from the roof). A bot up on a building ignores the flat route map and does not walk, back or strafe off a drop
  unless its target is below (`ledge_guard`), so it holds its range from the roof or its top step. Sight was already eye to eye (the
  brain's `can_see`). Tests for each; nothing runs on tables without walkable tops.
