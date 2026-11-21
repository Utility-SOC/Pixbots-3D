# Handoff: where we are (read this first in a new session)

- **Repo:** `/home/utility/pixbots/Pixbots-3D`. Work branch `autonomy/world-2026-11`; `origin/main` is pushed from it with `tools/push_main.sh autonomy/world-2026-11` (runs the tests, fast-forwards main, pushes). Pixbots-G is read-only reference (never edit it).
- **Check everything:** `tools/validate.sh` (add `--quick` to skip the GL steps). Close any running `pixbots` window first. Regenerate story docs with `python3 -I tools/story_table.py` after editing `config/story/beats.json`.
- **Garage editor (new):** `target/release/pixbots --editor --garage` then F4 to grant tiles; keys and rules in `GARAGE_EDITOR.md`. Headless: `--garage-script "grant Weapon_Mount 0; select Weapon_Mount 0; place torso -1 -1; flow on" --garage-u 1 --shot out.ppm`.
- **War Room (new):** `target/release/pixbots --learn` plans waves from `learned.json`; `V` opens it in the garage. Headless: `--learn --auto-waves --fire --enemies 0 --seconds 60`. Details in `WAR_ROOM.md`.
- **Packets and charge (new):** `--packets` makes every mount fire its energy's shot; holding fire is weak, a full charge meter is full damage (`PACKETS.md`). Difficulty is six tiers incl. Spicy (`DIFFICULTY_AND_CAT.md`). Major Tom is hostile if provoked: try `--cat-angry`.
- **Try it:** `target/release/pixbots --map l --theme felt --room shop --terrain gothic --nests 1 --story`. Keys: Enter wave, 1-4 weapons, F4 loot panel, Tab garage, F1 free camera.
- **Docs by topic:** `ROADMAP.md` (order of work), `STORY_BIBLE.md` + `STORY_BEATS.md` (generated) + `WORLD_STYLE.md` + `CORPS.md`, `TERRAIN.md` (generated tables), `LOOT.md`, `FORMS.md`, `HOBBY.md`, `MODES.md`, `DIFFICULTY_AND_CAT.md`, `LEARNING_WARROOM.md`, `GARAGE_EDITOR.md`, `WAR_ROOM.md`, `PACKETS.md`, `VEHICLES.md`, `DICE_BOTS.md`.
- **Code map:** sim `crates/pixbots_sim/src/` (`world.rs` main, `terrain.rs`, `recipes.rs`, `loot.rs`, `map.rs`); builds and story `crates/pixbots_build/src/` (`story.rs`, `form.rs`, `cutscene.rs`, `frank.rs`); app `crates/pixbots_app/src/` (`renderer.rs`, `scenery.rs`, `terrain_art.rs`, `hud.rs`, `main.rs`).
- **Decisions from you (do not re-ask):** 7 makers = G's 7 brands, one archetype each (fantasy with wizards and treants, magitech, deco AWACS, and so on); one money and one Scrap; story arc one ends at wave 150 on a question; Major Tom jumps from wave 75, off in multiplayer unless enabled; LAN multiplayer first; players discover the story, Frank slips, reps hint; one throne and one dragon per map; no people shown harmed, wrecks only.
- **Standing rules:** keep defaults unchanged behind flags until you approve; commit to main every 30 minutes or at a major benchmark while you are away; validate seriously; no uploads of player data.
- **Open:** see the bottom of `ROADMAP.md` and `STORY_BIBLE.md` ("left open").

## Open findings (verified by experiment, not yet fixed)
1. **Explained, not a bug: pilot-AI duels at zero aim noise.** A noise-free AI aims at one fixed point (10 m above the target's base) so its shots dig a single tunnel through a stationary block (6 cubes in a row) and then pass through the hole; the core sits lower and is never hit. Real enemies have aim noise and moving targets. Consequence for tests: duels are not a reliable way to kill things, so the campaign soak destroys enemies with `debug_kill_enemies`. (If we want AI to hunt the core, aim lower or add vertical jitter.)
2. **Navigation fields point at player 0 only.** Allies or enemies hunting another target need a field per target (cheap, but not built).
3. **An AI pilot chases the nearest scarab** instead of the wave when nests are on (expected; humans clear nests on purpose).
4. Lives are defined in `Difficulty` but not enforced; the HUD does not show the tier yet.
