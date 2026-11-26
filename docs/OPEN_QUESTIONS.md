# Open questions, as questions

**All answered 2026-11-26: see `docs/DECISIONS_2026-11-26.md`** (the user's four answers and a decided default for every other question). The text below is kept for the reasoning.

Written 2026-11-26. Each is a question you can answer in a word or a number. Under each: **what I assumed** (what the build does now) and **my bias** (why I leaned that way, so you can discount it). If you answer nothing, the assumption stands.

## My general biases (they colour every answer below)
- **I trust tests and benches more than they deserve.** The KPI bench flies the build with a plain hunting AI on both sides and the smart AI off; it measures arrival time as much as killing. Its numbers are evidence about the sim, not about how the game feels.
- **I build behind a flag and leave the default alone.** That keeps your game from changing under you, but it also means several finished systems have never been the default and have never been felt. I may be too timid about defaults.
- **I prefer data to code.** I have moved a lot into `config/tables`. Some of it you may never edit; the cost is more files.
- **I optimise for what I can check headless.** What I cannot check by looking (feel, readability, sound, the modtool windows) I under-weight.
- **I have not played the game.** Nobody has played anything built in the last two nights.
- **I copy G's numbers by default** (the older Godot game): a number "from G" is not a number I tested.

## Act one and the campaign
1. **Should waves 10 and 20 be small generated bosses ("floor managers") and wave 25 a tournament with no boss, or should wave 25 have a boss too?** Assumed: bosses at 10 and 20, the tournament after 25. Bias: I did not want to stack a boss on a tournament.
2. **On waves that are both a boss wave and a tournament wave (50, 100, 150, 200), boss first and tournament after, or one of them skipped?** Assumed: boss first, tournament after. Bias: more content, but a long evening.
3. **Should the story's wave-135 "finals draw" scene (Hrothgar, Dan, Evan) be rewritten to be about the Grand Championship at wave 200?** Assumed: yes. Bias: it keeps the story coherent; I did not rewrite it.
4. **Does the roster of new enemy roles at waves 12, 14, 16, 18 (scout, brute, support, jammer) match what you want, and should they be the default or stay behind `--procedural-enemies`?** Assumed: those waves; flag-only. Bias: I picked the order so each new role teaches one idea (circle, shield, heal, jam).
5. **Cloaked assassins from wave 8: right wave? Should an enemy that decloaks to fire get an ambush bonus like yours (x2.5 for a quarter second)?** Assumed: wave 8, no bonus. Bias: I did not want to make the first cloak unfair.

## Elements (see `docs/ELEMENT_CURVE.md`)
6. **Do you accept the order kinetic and fire, ice and lightning, pierce and poison, vortex and explosion, vampiric, nuclear, one or two per act?** Assumed: yes. Bias: the research gave principles, no counts; every number is mine.
7. **May the garage's element picker be locked until you have met an element (a toast and a Frank line the first time)?** Assumed: yes, with the testbed and retail-off runs fully open. Bias: I weight new-player overload over veteran freedom.
8. **How should an element unlock: by reaching the act, by a drop, by a Frank scene, or by buying an infuser chip?** Assumed: reaching the act plus the first sighting. Bias: simplest to build and test.

## Balance (the bench says the gap is in enemy hit points)
9. **At wave 100, how many seconds should a full-Mythic build need to clear a wave: 10, 30, 60?** Assumed: 30 to 60. Bias: I think a beast should still be fought a little. Today it is about 6 to 7 seconds and untouched.
10. **Should enemy hit points follow the player's damage per second with a ceiling above 20x (I would try 200x), and should that be the default?** Assumed: yes to a higher ceiling, not the default until you have felt it. The bench showed even hit points x110 only moved the wave time from 6 to 5 seconds, so something else (the shot cap, enemy count) matters too.
11. **Is the 50,000 shot cap still what you want?** Assumed: yes, with `--soft-damage` (k = 800, a Mythic 50,000 becomes about 3,900) as an option. Bias: I anchored on the starter's 320 shot being unchanged.
12. **Should the soft compression and power scaling become the default?** Assumed: no, until you have played them.
13. **Heat: is a 2 second vent right? Do shields heat the torso? Does venting also stop shields and healing?** Assumed: 2 s; yes; no (only guns stop). Bias: I want venting to be a choice, not a punishment.
14. **Should enemies heat and vent too?** Assumed: yes later; today only the player. Bias: symmetry.
15. **The starter cannot kill a wave-1 ranger in 120 seconds in the bench. Is that a real balance problem (raise the starter's damage or weaken the ranger) or a bench artefact?** Assumed: mostly artefact; I added a retreat floor so rangers stop kiting forever. Bias: I distrust my own bench's AI.
16. **Is the retreat floor right: a bot backs away only while the target is farther than half its preferred range (a ranger stands and fights inside 115 m)?** Assumed: yes. Bias: it fixes endless chases; it also changes how rangers feel.
17. **Are the difficulty factors for enemy power (Easy 0.4, Medium 0.7, Hard 1.0, top 1.3) right?** Assumed: yes (your recommendation, 2026-11-25).

## Missiles and weapons
18. **Missile rethink (P3.5): do you want missiles as (a) slow homing packets whose element mix decides what they do, (b) a separate ammo economy, or (c) area denial?** Assumed: (a), because the rack already takes packets. Bias: it reuses the most.
19. **Should the generic missile body be coloured by composition (the plan's fixed part)?** Assumed: yes.
20. **Do you want hit-stop, camera kick, floating damage numbers and enemy wind-up glows (the rest of the feel pass), and which first?** Assumed: all, in that order: wind-ups, kick, numbers, hit-stop. Bias: hit-stop touches the sim clock and is the riskiest.

## Kits, paint, characters
21. **How is a body kit of a given tier earned: bought in the shop by rarity, dropped, or both?** Assumed: not decided (the garage picker still shows kits without tiers). The champion kit is only the tournament prize (your decision).
22. **Paint on a kit: is "the three most-used colours of the kit take your main, limbs and trim pots" acceptable, or must "main" always be the torso, arms and head?** Assumed: by how much of the kit each colour covers. Bias: it needed no change to the kit code.
23. **Which tournament characters have a face you want me to build with the figure tool, and what do they look like?** Joe is the one without a figure. Assumed: none built. Bias: I will not guess a character's face.
24. **Heartwood's signature is now a Heartwood Beacon. In what order should the other seven signature tiles from G (jammer shield, ally cloak, counter tiles, mobility core, resonator, splitter, sensor, sniper mount) be ported, and is Prime's Accumulator and Gridwork's Microcore enough for those brands until then?** Assumed: bay order, one per maker. Bias: the ones that reuse existing systems first.

## Modes
25. **Masochism: are the five steps (SWARM, QUICK, BRUTAL, CROWDED, NO MERCY) and the unlock rule (reach wave 25 with the level on, per maker) right, and what should the cosmetic prestige be?** Assumed: yes to both; no prestige built. Bias: cosmetic prestige is yours to choose.
26. **Daily run: is "later wave, then higher score" the right ranking, and should a run with a mod count?** Assumed: that ranking; mods allowed locally but daily runs should be marked. Bias: I did not build the marking.
27. **Puzzles: a PUZZLES row on the title, unlocking one after another?** Assumed: yes, sequential. Bias: I follow the research (isolate, then escalate).
28. **Should the garage hide buttons until they matter (discovery), with a "?" to show everything?** Assumed: yes. Bias: new-player overload again.

## Release and process
29. **Is Windows plus Linux through GitHub Actions the first release target, and is a private repo with Actions available?** Assumed: yes. The workflow has never run.
30. **Who runs the five outside playtests, and when?** Assumed: you, after you have played it yourself for an hour. Bias: I think the game needs your own pass before anyone else's.
31. **Is it right that the tools may overwrite files in `config/` (with a `.bak`), or should the tools write only into a mod folder?** Assumed: config with `.bak`. Bias: simplest for you; riskier for a shared repo.
32. **Gamepad and Steam Deck (P4.9) and LAN co-op: before or after the first outside playtest?** Assumed: after.

## The AI learning the player (added 2026-11-25 evening, `docs/EXEC_PLAN.md` section 0.4)
33. **Should lessons be kept per maker or build style, or one profile for you whatever you fly?** Assumed: one profile, split only where the evidence differs by build style. Bias: more data per lesson.
34. **Should a new save (or a new player on the same machine) start from zero, or from the lessons already on disk?** Assumed: lessons belong to the save folder; a new save starts from zero, with an option to carry them over.
35. **May wave 1 use what it learned at once, or should early waves hold back (one or two lessons) so a new run still starts gently?** Assumed: one or two lessons on waves 1 to 5, more as waves and difficulty rise. Bias: your "dumb early enemies fine".
36. **Should the game tell you when it uses a lesson (a toast, the War Room), or should you have to work it out?** Assumed: say it the first time, and the War Room lists them all. Bias: G's "surprising the director is the visible win".
