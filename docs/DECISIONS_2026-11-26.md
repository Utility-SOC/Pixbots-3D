# Decisions, 2026-11-26

The user asked for every open question to be answered with a rational default ("if you can come up with a rational answer, just go with it, we can go back and edit later"), playtest work to go to the back of the queue, and elements to come in from weakest to strongest with nuclear around wave 50. The four questions only the user could answer were asked; everything else below is decided here and can be changed by editing this file and the data it names.

## The user's answers (2026-11-26)
- **Audience:** everyone, family-friendly. Easy to start, deep to master; nothing grim; little reading; humour that works for kids and adults (Pixar rule).
- **Release:** itch.io first (free or pay-what-you-want), then Steam. **Every cosmetic is earned in play, never sold.**
- **GitHub:** the code is on GitHub (origin/main). Actions and distribution builds later.
- **Multiplayer:** after the first release.
- **Looks:** "beautiful, and still working on this old laptop" (Intel HD 4000): the presentation budget is about 2-3 ms of post effects at 1366x768.

## Elements: weakest to strongest, nuclear at wave 50
Supersedes the act-by-act table in `docs/ELEMENT_CURVE.md` (its principles stand: one new element at a time, taught alone first, recalled later).

| Wave | Element | Why it sits here |
|---|---|---|
| start | Kinetic | the baseline every starter fires |
| 5 | Fire | the simplest to read: a visible burn; teaches the infuser |
| 10 | Poison | a second damage-over-time, slower and sneakier; answers the healer role soon after |
| 15 | Ice | the first control element (slow) |
| 20 | Pierce | goes through shields: answers the shielded brute |
| 25 | Lightning | chains between bots: the first "many at once" element; arrives with the first tournament |
| 30 | Vortex | pulls bots together: positional play |
| 35 | Explosion | area damage: pairs with vortex |
| 42 | Vampiric | sustain and homing |
| 50 | Nuclear | the capstone: three blast shells |
| 51-200 | none new | combinations, mastery, tournaments |

An element is met when its wave is reached (a toast and a Frank note the first time); the garage's element picker offers only met elements, except on the testbed and `--retail`-off runs.

## The open questions (`docs/OPEN_QUESTIONS.md`), decided
1. Small generated bosses at 10 and 20, the tournament after 25 without a boss: **yes**.
2. Waves that are both boss and tournament waves: **boss first, then the tournament**.
3. The wave-135 "finals draw" scene: **rewrite it about the Grand Championship at 200** (story pass).
4. New roles at 12/14/16/18 and procedural enemies: **those waves; procedural enemies on by default** (the user's aim: as little hand-built enemy data as possible).
5. Cloaked assassins from wave 8, no ambush bonus; **add a shimmer, a hum and a forced reveal 0.5 s before a cloaked bot can hit** (research: fair stealth).
6. Element order: **as above** (weakest to strongest, nuclear at 50).
7. Lock the element picker until met: **yes**.
8. Unlock by reaching the wave, with the first sighting toast: **yes**.
9. A full-Mythic build at wave 100: **30-45 s to clear a wave**, and it should take some damage.
10. Enemy power follows the player's, ceiling 200x: **yes, default on once the bench (C1) confirms the numbers**.
11. The 50,000 shot cap: **keep it, with soft compression on**.
12. Soft compression and power scaling default: **on** (with 10).
13. Heat: **2 s vent; shields heat the torso; venting stops only guns. Heat comes in from act 3 (wave 51)**, so new players meet it late.
14. Enemies heat too: **yes, later** (after AI work).
15. The starter that cannot kill a wave-1 ranger: **a real problem; fix it** (the starter must clear waves 1-5 in 20-40 s; research target).
16. Retreat floor: **keep**.
17. Difficulty factors: **keep** (Easy 0.4, Medium 0.7, Hard 1.0, top 1.3).
18. Missiles: **(a) slow homing packets whose element mix decides what they do**; the area mode stays as an option on the rack.
19. Missile body coloured by its element mix: **yes**.
20. Feel pass: **all of it, in the research's order** (hit flash and hit-stop, trauma camera shake, wind-up glows, damage numbers, impact particles), each with an off switch.
21. Kit tiers: **both: the shop sells a maker's kit tier once you have reached that league; tiers also drop rarely. Champion kits only as tournament prizes.**
22. Paint channels: **the declared palette** (done 2026-11-26).
23. Faces: **build Joe** (a ranger: a hood, a long scope, a poncho) in the figure tool; the rest keep their designs.
24. Signature tiles, weakest to strongest: **Keeneye Sensor, Velocity Mobility Core, Aegis Jammer Shield, Shadow Cloak, Gridwork Resonator/Splitter, Prime Circuit, Farsight Sniper Mount** (Heartwood's Beacon is in).
25. Masochism: **the five steps stand; prestige is cosmetic: a bell trim and a badge colour per level cleared**.
26. Daily run: **later wave, then higher score; a run with mods or a changed tables fingerprint is marked MODDED and does not set the day's best**.
27. Puzzles: **a PUZZLES row on the main menu, unlocking one after another**.
28. Garage discovery: **yes: the first visits show only what is needed; a "?" shows everything**.
29. Release: **itch.io first, then Steam** (the user). GitHub Actions later.
30. Outside playtests: **the user, last in the queue**.
31. Tools write into `config/` with `.bak`: **yes** (the user is the developer).
32. Gamepad and LAN: **after the first release** (the user).
33. AI lessons: **one profile for the player, split by build style only where play really differs**.
34. Lessons and saves: **lessons belong to the player, not a save: every save and new game uses them** (the user: "wave 1 should be smarter every time I play it").
35. Early waves: **one lesson on waves 1-5, two by wave 10, more as waves and difficulty rise**.
36. Showing lessons: **a toast the first time a lesson is used, and a War Room dossier listing them all** (research: "if it isn't obvious, it's too subtle").

## Other choices made the same day
- **Six champion kits**, one per league: Common bronze, Uncommon silver, Rare sapphire, Legendary gold, Mythic prismatic, Grand Championship platinum and crown; each on the sponsor's own kit.
- **A farm table:** the farm tables play in the farm backdrop on a ploughed-field surface.
- **Tournament boards** show only the sponsor; **each table has its own ads**.
