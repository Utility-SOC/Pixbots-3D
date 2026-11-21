# Handoff: where we are (read this first in a new session)

- **Repo:** `/home/utility/pixbots/Pixbots-3D`. Work branch `autonomy/world-2026-11`; `origin/main` is pushed from it with `tools/push_main.sh autonomy/world-2026-11` (runs the tests, fast-forwards main, pushes). Pixbots-G is read-only reference (never edit it).
- **Check everything:** `tools/validate.sh` (add `--quick` to skip the GL steps). Close any running `pixbots` window first. Regenerate story docs with `python3 -I tools/story_table.py` after editing `config/story/beats.json`.
- **Try it:** `target/release/pixbots --map l --theme felt --room shop --terrain gothic --nests 1 --story`. Keys: Enter wave, 1-4 weapons, F4 loot panel, Tab garage, F1 free camera.
- **Docs by topic:** `ROADMAP.md` (order of work), `STORY_BIBLE.md` + `STORY_BEATS.md` (generated) + `WORLD_STYLE.md` + `CORPS.md`, `TERRAIN.md` (generated tables), `LOOT.md`, `FORMS.md`, `HOBBY.md`, `MODES.md`, `DIFFICULTY_AND_CAT.md`, `LEARNING_WARROOM.md`, `VEHICLES.md`, `DICE_BOTS.md`.
- **Code map:** sim `crates/pixbots_sim/src/` (`world.rs` main, `terrain.rs`, `recipes.rs`, `loot.rs`, `map.rs`); builds and story `crates/pixbots_build/src/` (`story.rs`, `form.rs`, `cutscene.rs`, `frank.rs`); app `crates/pixbots_app/src/` (`renderer.rs`, `scenery.rs`, `terrain_art.rs`, `hud.rs`, `main.rs`).
- **Decisions from you (do not re-ask):** 7 makers = G's 7 brands, one archetype each (fantasy with wizards and treants, magitech, deco AWACS, and so on); one money and one Scrap; story arc one ends at wave 150 on a question; Major Tom jumps from wave 75, off in multiplayer unless enabled; LAN multiplayer first; players discover the story, Frank slips, reps hint; one throne and one dragon per map; no people shown harmed, wrecks only.
- **Standing rules:** keep defaults unchanged behind flags until you approve; commit to main every 30 minutes or at a major benchmark while you are away; validate seriously; no uploads of player data.
- **Open:** see the bottom of `ROADMAP.md` and `STORY_BIBLE.md` ("left open").

## Open findings (verified by experiment, not yet fixed)
1. **Pilot-AI duels never finished** (test experiment): with the player driven by `command_for` (same controller as enemies) against slow unarmed targets on the plain table, 2 simulated minutes at ~105 m produced shots in the air and zero kills, aim looked correct (yaw matched the bearing). Enemies do damage the player in the same setup, so check shot-versus-target geometry for AI shooters before the War Room work relies on AI-vs-AI fights (carrier mode and allies). The campaign soak therefore kills enemies with `debug_kill_enemies` after 10 s instead of relying on a pilot.
2. **Navigation fields point at player 0 only.** Allies or enemies hunting another target need a field per target (cheap, but not built).
3. **An AI pilot chases the nearest scarab** instead of the wave when nests are on (expected; humans clear nests on purpose).
4. Lives are defined in `Difficulty` but not enforced; the HUD does not show the tier yet.
