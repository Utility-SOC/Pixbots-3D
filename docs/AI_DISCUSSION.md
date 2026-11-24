# Enemy AI: where it stands and what to decide (for our chat)

Written 2026-11-23 after phases 1 to 6 and most of 8 went in. Phase 7 (enemy intelligence) was left alone on purpose, because the choices are yours.
Everything below is fact from the code, then questions, then my recommendation. Nothing here is built.

## What the enemy does today
- **One brain per bot** (`pixbots_sim::ai`): face the nearest living enemy-team bot, close to a preferred range (120 m) or back off, strafe a little while holding it, aim with a small noise refreshed every third of a second, fire in bursts (40 ticks on, 50 off) when roughly aligned and in range.
- **Always knows where you are**, with two exceptions that exist now: a **cloaked** player is only noticed within 30 m, and a **jammer** field multiplies enemy aim error (up to 7x) inside it.
- **Walks round terrain** by following the flow field toward the player when a piece blocks the straight line.
- **Waves are planned by data** (`pixbots_director`, the War Room): per wave a list of squads, tactics (swarm, pincer, synchronized strike), formation spread, stock builds by wave band. Learning happens between waves from a small telemetry record (`learned.json`). The sim only follows the plan.
- **Builds:** enemies use real hex grids from the auto-fill, a stock by wave band (`enemygen`), five templates.

## What I added that the AI does not know about
| Thing | What an enemy does about it today |
|---|---|
| Ground vents (lava, geyser) | Walks straight in and gets hurt. It is a tool for you, but a bot never steps away from a warning ring. |
| Burning oil slicks | Same: walks in. |
| Unexploded shells | Same: a bot beside one sets it off, and so do you. |
| Capture rings | Ignored. Only the player captures them. |
| Extraction marker | Ignored. The wave is the same enemy set; nothing spawns more. |
| Cloak | Loses the target beyond 30 m and **stands still** (no search, no patrol). |
| Jammer | Only worse aim. It does not know it is jammed. |
| Statuses (burn, poison, ice, shock) | Takes them, never reacts (no panic, no retreat to heal). |
| Lives and reboot | A rebooted player appears at the spawn point; enemies do not know to leave it alone, so spawn camping is possible (2 s of grace helps). |
| Drone orders | Irrelevant to enemies. |

## What G has that 3D does not (read, not ported)
`SquadDirector` (1,987 lines), `SquadTactics` (plans pick who pins, flanks, holds back, baits), `CoverSense` and `CoverBrain` (use obstacles as cover), `HazardSense` (a bot steps out of a vent about to erupt or a burning slick; **how wary a bot is rises with difficulty**, so Casual squads still wander in), `MovementHabits` (what range you keep, whether you retreat or camp), `PlayerModel`, tactic genomes and gene pool, boss profiles and `BossBrain`, rival profiles, jammer and support and scout bot roles.

## Questions
1. **Hazard sense.** Should some bots avoid vents, slicks and shells? G ties the share of wary bots to difficulty. Keep that (e.g. Easy 0%, Medium 25%, Hard 60%, Why 90%) or make it a per-role trait (scouts careful, brutes careless)?

Per role makes good sense

Follow-up (2026-11-24): scouts and snipers are better at noticing hazards; brutes and support are a little less attentive.
2. **Searching.** When you vanish (cloak), should an enemy go to your last known position, search for some seconds, then give up and idle, or patrol? Does a shot you fire while cloaked reveal you (it already breaks the cloak) and do enemies hear it?
Yes, barring the use of some silencing technology - not sure what that looks like
3. **Always knowing where you are.** Is that acceptable as the default, or do you want line of sight and a short memory (they chase the last place they saw you)? Line of sight is cheap on the table; it changes how pillars and terrain feel a lot.
Short memory, I should be able to duck behind terrain and give them uncertainty they need to deal with


4. **Capture rings.** Should squads capture empty rings? What would an enemy buff do (it cannot be "weapons +12% for the player"), or should enemies only **contest** a ring (their presence stops your progress)?

Yes, capturing should be of value to them, and they should get bonuses from it
5. **Extraction waves.** While the marker is up, should reinforcements keep arriving (G: replacement squads every 1.5 s after the marker opens), or stay a fixed set? This sets how dangerous the walk is.
yes. 

6. **Squads.** First version: how many roles (brute, skirmisher, sniper, support, jammer, scout?) and how many tactics beyond the three that exist? One tactic that uses cover?

all of the roles, and three tactics per for right now (aggressive, cautious, defensive) 

7. **Cover.** Should enemies shelter behind pillars and peek, or is the open-table brawl the identity of the game?

they should use cover and peek

8. **Spawn camping.** After you reboot, should nearby enemies back off for a few seconds (fair, but readable as the game being kind) or stay (dangerous, and the 2 s grace is the only protection)?

2s invulnerability after respawn, it is my job to get me out of trouble.

9. **Reacting to status.** Should a burning bot run for water, a frozen one fire anyway? Probably not worth it. Say if you want any.

that'd be cool, but later.


10. **Bosses.** G has a boss kit with signature moves (`BossProfile`, `BossBrain`, `BossEvolution`). Which waves, and do you want them designed by hand (the story beats) or evolved?

Evolved, but it is okay gor there to be some handbuilt templates as seeds for the eventual evolution.

11. **Fairness and cheating.** Enemy aim noise and speed are the only knobs now. Do you want enemy accuracy to scale with wave, or only their numbers and builds?

Builds and wave, dumb enemy bots early on are fine. 

12. **Learning, stages C and D.** Composition editors and tactic breeding are still open. Do you want to keep investing there, or is the escalation by builds enough for now?

please invest in those, I want the AI to evolve in a possibly cruel way. 


13. **Cost.** Squads with replans at 4 Hz are cheap, per-bot cover queries are not. Do you want a hard enemy cap per wave, and what frame budget on your machine (I can only test on this one)?


I think the squad replans make sense - I can see cover queries being expensive. Is there an easier way to leverage cover? (Only some types of structure/cover counting as cover?) and it is okay for things to only check for cover periodically, if they are running to attack me, they probably aren't looking for cover at all. 

## What I would do first (small to large)
1. **Hazard sense** (small, readable, uses what exists): a wary share by difficulty; wary bots will not path into a warning ring, a burning slick or within 40 m of a shell.

That sounds dound
2. **Search** when the target is lost: last known position, a short spiral, then idle. Needed for the cloak to be a real tool, not a bug.
3. **Line of sight + memory** if you want it (pillars start to matter).
4. **Squad roles and one cover tactic.**
5. **Enemy ring contest.**
6. **Bosses** last, with the story.

Each step gets a test, a scenario in the wave bench and a perf check, and nothing changes the default hash.
