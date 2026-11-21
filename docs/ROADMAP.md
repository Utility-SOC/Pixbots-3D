# Roadmap: every suggestion, critiqued and put in order (2026-11-21)

One list for all your suggestions since the garage block. It replaces nothing: `docs/WISHLIST.md` stays the original queue, `docs/HANDOFF.md` is the where-are-we page for a new session. Order is by what unlocks what, then by value per effort. **Context rule for sessions:** each item names the doc to read and the test or script that proves it, so a fresh session loads one doc, not the whole history.

## Done (branch `autonomy/world-2026-11`, pushed to main in stages)
Terrain classes, nests, rubble, hazards and enemy navigation; 9 terrain families with models and recipes; story spine (30 beats, queue, window sky and shutters, generated scenes, `--story`); shop table wall, carpet and linoleum floor, maker wall ads; loot port with the F4 debug panel; Frank and Major Tom as suited figures; forms storage; design notes for corps, hobby, dice bots, vehicles, difficulty and the cat, learning and the War Room, modes and LAN. Proof: `tools/validate.sh` (tests, perf gate, story data, GL smoke per family, frame times).

## Order of work (with the critical verdict)
**A. Cheap and in flight (this session)**
1. **Terrain: unique landmarks and a true colossus.** One dragon and one throne per map (never repeated); dragon scaled toward 20 bots tall. *Verdict:* the current dragon is a quarter of that; scale it, keep it a footprint of a few blockers, test spawn clearance and connectivity. Docs: `docs/TERRAIN.md`.
2. **Terrain: the new families you listed** (city, fort ladder from mission walls to a modern base, castle, canyon and mesa, wizard towers, giant cyberpunk pyramid, crash sites, battlefield aftermaths). *Verdict:* mostly data plus models in the existing classes (blocker, cover, rough, hazard, destructible); aftermaths are vehicle wrecks and craters only (tone guard). No new engine work, so do it now. Multi-level pieces wait for C2.
3. **Scrolling wall ads** (DONE 2026-11-21: LED boards on every free table side from wave 100, tape mesh scrolled and clipped in the shader; also done: seven new terrain families, unique landmarks, difficulty tiers in the sim).
   *Original note:* *Verdict:* worth doing, but it is a story channel, so it needs the beat trigger (wave 100 and up, data already in `beats.json` `wall_ads`). Build it as a small dynamic strip (about 40 boxes re-uploaded per frame, under 0.1 ms), not a shader time uniform; text from a 5x7 block font (letters needed beyond the seven brand glyphs).

**B. Foundations that unlock most of the rest (next sessions, in this order)**
1. **Garage tile editor and energy flow in 3D** (BUILT 2026-11-21 behind `--editor`; see `docs/GARAGE_EDITOR.md`). Packet-to-shot BUILT 2026-11-21 behind `--packets` (`docs/PACKETS.md`). Still to do: balance, G's crits and Mythic patterns, whole-component placement, tile levels and chips (need Scrap), clicking hex edges for faces, making `--editor` the default.
2. **Data-driven wave director** (`pixbots_director`: `WavePlan`, difficulty tiers, the seeded `event` stream). Prerequisite for the War Room learning, Major Tom, dropship and carrier modes. Doc: `docs/LEARNING_WARROOM.md`, `docs/DIFFICULTY_AND_CAT.md`.
3. **Difficulty tiers** (BUILT in the sim 2026-11-21 with a capped hp scaling; still to do: lives, HUD tier display, near-peer scaling with the War Room).

**C. Systems on top**
1. **War Room learning core and UI** (stages A and B BUILT 2026-11-21 behind `--learn`, see `docs/WAR_ROOM.md`; stages C and D still to do): lightweight, between waves, loading screens allowed. *Verdict:* port the core (about 1.5k lines of Rust), not G's 7k lines; swapping AI profiles, unit composition and enemy composition lands with stage C.
2. **Multi-level terrain** (floors, ramps, platforms: sim ground height, shot and camera occlusion, nav layers). Needed for skyscrapers you can fight on, fort walls, the throne platform.
3. **Major Tom's table jumps** (BUILT 2026-11-21, see `docs/DIFFICULTY_AND_CAT.md`; still to do: sound, thump camera shake, Scrap reward once Scrap exists).
4. **Corps, body shop, paint, Forms integration,** (body kits BUILT 2026-11-21 as smooth decorative shells, one per maker, behind `--kit`; see `docs/BODYKITS.md`; still to do: choosing and earning kits in the garage and body shop, paint, the eighth maker proposal)   sculpting tool with Scrap** (`docs/CORPS.md`, `docs/FORMS.md`, `docs/HOBBY.md`). Needs B1. Currency rules decided: one money, one Scrap.
5. **Hobby features** by tier in `docs/HOBBY.md` (paint layers and Quick Paint first, then sprues, booster packs, dice, trophy shelf, photo mode).

**D. Later, and why not sooner**
1. **LAN multiplayer** (first multiplayer): host-authoritative, command and snapshot transport already exists, state hash for drift. *Verdict:* do it after B2, because multiplayer needs the wave plan to be data (a host sends a plan, not a random seed's side effects), and after the sim stops changing shape weekly.
2. **Co-op, dropship, carrier modes** (`docs/MODES.md`): co-op rides on LAN; dropship needs a landing-zone choice UI and a telegraphed shockwave (reuses the Major Tom landing code); carrier needs AI allies and the War Room (learning sees allies' fights).
3. **Vehicles** (tank first) and **dice bots**: each is a new movement model or buff system; see `docs/VEHICLES.md`, `docs/DICE_BOTS.md`.
4. **Heat layer and armour:** G's heat is on hold; design pass with you first.

## What I recommend we do not do
- Internet multiplayer, matchmaking, accounts, any real-money feature, any upload of player data (the story's "telemetry" is fiction and stays local).
- Playable flyers (you already ruled this out for now), a rewrite of G's AI line by line, or learning inside the tick.
- Terrain that must be read as text: every mechanical class keeps its colour mark and silhouette.

## Optimization and budgets (kept in the validation script)
HD 4000 frame p95 at most 33 ms with 12 enemies firing in every terrain family and the shop room (now about 7 to 9 ms); sim tick under 3 ms in the soak (now about 0.12 ms); a terrain table under 40,000 triangles; a form under 2,500 triangles; learning under 5 ms per wave. Close any other running pixbots window before measuring: a second window doubled the frame times in testing.
