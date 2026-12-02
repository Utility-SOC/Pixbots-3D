# Morning Questionnaire (2026-12-01)

Here are the design/playtest decisions needed before pushing further on these systems:

## 1. Multiplayer: Game Types, Map Types, and Plugins (`pixbots_net` + `tools/test_lan.sh`)
1. **Co-op wave progression:** Right now `--game-type coop` spawns one wave of `2 * players` starter bots and ends the match when cleared. Should co-op run **continuous waves** (advancing wave 1 -> 2 -> 3... with enemies scaling up), or **single-match waves** (fixed wave count like 3 or 5 waves per match)? Continuous waves, giving the players the ability to vote every ten waves if they want to keep going, whoever votes yes, stays, whoever votes no, leaves.
2. **Co-op enemy roster:** Should co-op use the full procedural/campaign enemy roster (`gunner`, `pyro`, `ranger`, `assassin`, `warden`) instead of starter-template bots, and should co-op allow Major Tom / bosses on wave 10+? Major Tom should be able to be toggled on and off in game settings. there should be 'boss run' which is nothing but bosses and aircraft carriers, and 'standard run' which is just the game as it is


3. **Teams mode (`--game-type teams`):** Right now slots alternate Team A / Team B (`slot % 2`). Should players be able to pick their team in the lobby, and should friendly fire be off? players should be able to pick, the host should be able to toggle (Just like Major tom)
4. **Plugin / Mod sync (`--plugins`):** Right now the server checks that connecting clients have the exact same loaded mod names (`modfs::loaded()`). Should the server only check the names + sim fingerprint, or also allow/reject mods that only change visuals/story?
allow story mods, visual mods are tricky because there are ways to cheat using visual mods. Allow host to toggle this.

5. **Custom terrain files in LAN (`--map-type`):** Currently `--map-type` supports all 18 procedural `recipes::Family` biomes (`city`, `forest`, `fort`, `arena`, `coast`, `canyon`, `wizard`, `megacity`, `crash`, `aftermath`, etc.). Do you also want `--map-type file:<name>` for hand-made `config/terrain/*.json` maps?
Yes

## 2. Balance & Feel (from `docs/TODO.md` & `docs/EXEC_PLAN.md`)
6. **KPI / Balance tuning (`--soft-damage` / `--power-scaling`):** Both are implemented off-by-default because they change feel. Where do you want the Mythic shot compression (`k = 800`) and power-scaling ceiling (`20x` vs higher) tuned after playtesting?
I have found the damage cap more a limitation than a boon at level 105, but don't know what happens at 50+
7. **Vortex pull strength (`70 m/s`) and edge margin (`14 m`):** Does vortex pull feel right, and did any enemy still get stuck in a table wall? I didn't notice any enemies stuck in a wayy, vortex pull should scale higher with more energy fed into it, If someone is throwing 6 million energy into a single vortex shot it should be able to pull half the map (I don't know if those numbers are exactly right, but it should scale up when more is invested in it)

8. **Waves 1–5 enemy count & stage plan cadence:** Should waves 1–5 stay at 1 enemy, and does changing tables every 5 waves feel right?
Wave 2 should have 2 enemies, and it can scale to 3 at 4.

9. **Turned-on-by-default flags:** Ready to enable `--procedural-enemies`, `--bosses`, `--soft-damage`, `--power-scaling`, or `--heat` by default, or keep them flag-gated until after playtesting?
procedural enemies are go, bosses are go, soft damage is pause, power scaling is go, heat is pause

## 3. Championships, Modes & Roadmap Priorities
10. **Championships (`docs/CHAMPIONSHIPS.md`):** What happens after wave 200 (loop Mythic leagues or a new tier), and what should unlock the cosmetic Champion Kit?

No idea yet, and 'winning' should unlock the kit.

11. **Next autonomous block:** Which of these should I tackle next while you're away?
    - **C1/C2 (Persistent AI Learning):** Fix KPI bench (`set_ai_smart(true)`) + implement L1–L5 so wave 1 enemies adapt to your habits across runs (`learned.json`).
    - **P2.5–P2.9 (Tactical AI):** Hazard sense, squad tactics, cover & peek, rings, reinforcements.
    - **Dropship / Carrier Modes (`docs/MODES.md`):** Landing-zone picker + shockwave or AI allies.
    - **Vehicle / Tank expansion:** Finish wiring tank/vehicle combat & HUD polish.
Sounds great - also it would be cool for there to be special levels/a minigame where the player can play the vehicles. not sure how it would work
