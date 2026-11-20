# Dream game: player complaints turned into motes of joy

Method: a web-research pass over comparable games (mech combat, wave-survival roguelites, build-your-own-machine games, tabletop and toy games, NPC tip systems). **Honesty note:** the researcher ran 11 searches and read search snippets and summaries, not full pages. No Reddit threads were retrieved. Items marked **V** were seen in a search result; items marked **BK** come from background knowledge and were not re-verified. Frequency labels are judgment calls. Treat this as a starting list to argue with, not evidence.

Searches that came up empty: Risk of Rain 2, BattleTech, Mech Arena, Titanfall 2, Lego Builder's Journey, Vampire Survivors critique, Warhammer readability, NPC barks (only tutorial complaints surfaced).

Fit with the game: tabletop shop, Lego-like voxel mechs, dice, tokens, a cat, fluorescent lights. Each entry is **complaint -> delight**. `Unresolved` items need a conversation.

## Controls and aiming
1. **Lock-on and camera fight each other** (very common; AC6 V, Daemon X Machina V). *Delight:* the torso aim point is a physical cat-laser dot with visible spring lag. A "sticky tape" soft-assist strength is a garage dial. When a lock slips, a rubber band visibly snaps and re-grabs with a click, so a miss reads as a mechanical event.
2. **Decoupled torso and legs disorient new players** (common, BK). *Delight:* masking-tape arrows on the felt show legs and torso headings. The tutorial is a two-token drill the shopkeeper slides by hand; aligning them gives a snap-in sound and a small combo bonus. *Already true in our build:* the HUD shows the aim point and the torso marker with a link line.
3. **Flying and boosting feel unfriendly** (Daemon X Machina V). *Delight:* no free flight. Verticality is hopping onto book stacks and boxes, with fixed arcs and a landing shadow. *Ours:* jumpjets exist, with a short hop; keep them ground-hugging.

## Camera and readability
4. **Swarms hide the action and tank framerate** (very common; Deep Rock Galactic Survivor V, Helldivers 2 V). *Delight:* strict silhouette-by-role (height = threat, base colour = type); a dice-shadow under anything about to attack; chalk or pip telegraphs on the felt. Cap on-screen entities at 60-80 and make the cap a story beat ("the table only fits a dozen minis; the rest are tokens on the card").
5. **Own projectiles versus enemy ones are hard to tell apart** (common, BK). *Delight:* "shiny is mine, matte is danger": friendly fire has studs and a fluorescent glow, enemy fire is flat matte paper shapes.
6. **Camera friction when the world is a table** (Tabletop Simulator V). *Delight:* a leashed "kid leaning over the table" camera; one recentre button that is the cat's paw tapping the lens; a turntable with detents in the garage.
7. **Effect noise** (common, BK). *Delight:* a "Clean Table" accessibility toggle swaps particles for flat sticker decals.

## UI, menus, inventory
8. **Sorting and selling parts is a nightmare** (common; Daemon X Machina V). *Delight:* a physical parts tray sorted by hex shape and energy type, a junk bin you flick pieces into, and a "Bag it" button that bags duplicates for one cash-register ding. The cat knocks one coin off the counter.
9. **Hex-grid energy flow is opaque** (very likely, BK). *Delight:* energy is marbles rolling down visible grooves; unpowered hexes get a flickering fluorescent sizzle; a "Test Roll" button drops a die and shows the exact path. *Matches:* G's packet inspector and conduit flow animation.
10. **No undo or sandbox in build screens** (common, BK). *Delight:* unlimited undo; saved "ghost builds" pinned as polaroids; a one-tap "Try on enemy" preview against the next wave's lead mech. *Matches:* G's test range.

## Build complexity and onboarding
11. **Steep learning curve, thin tutorial** (very common in builders; Besiege V, Scrap Mechanic V). *Delight:* "Starter Kit Mech", a pre-built box set. The first garage session is "open the box": three pieces, one flow. A "Show me" button has the shopkeeper's hand build the module on screen.
12. **Too many systems at once** (common, BK). *Delight:* tile types are gated by wave as sealed booster packs, each with a one-line card and one exemplar build.
13. **Sharing builds feels like cheating** (common, BK). *Delight:* blueprint index cards pinned on the shop corkboard; copying is encouraged, and modifying one earns "Remix" credit.

## Progression grind
14. **Slow, grindy meta-progression** (very common; Deep Rock Galactic Survivor V, Halls of Torment V). *Delight:* the shop's lost-and-found box, one guaranteed find per wave. Excess currency becomes visible shop improvements (trophies, shelves rearranged), so progress is spatial.
15. **Runs feel too long to start casually** (Halls of Torment V). *Delight:* a "five-minute lunch break" mode of three short waves; pausing in the garage dims the shop to "closing time".

## Loot and shop RNG
16. **Rerolls get expensive and bad luck ends runs** (very common; Brotato V). *Delight:* dice-driven shop with visible faces; spend a cat treat to lock a die before rolling; odds on a sticky note; bad rolls fill a visible pity jar.
17. **Opaque Luck stat** (Brotato V). *Delight:* Luck is a literal d6 in the garage whose modifier is printed on the die; players choose its faces.
18. **Wanted items never appear** (common, BK). *Delight:* a "wish list" sticker on a hex piece nudges the shopkeeper's rolls, with a clear cap so it is never a guarantee.

## Balance
19. **The meta solves the game** (very common; Robocraft V anecdote, Brotato V). *Delight:* "Table Rules" cards each wave (house rules like "no ranged" or "heavy mechs only") tilt the best build every run; a "Build Smell" meter nudges a one-note build without scolding.
20. **Nerfs wreck saved builds** (Robocraft V anecdote). *Delight:* never silent. Stored builds get a version note, a free refit "recall notice", and retired parts stay playable on a Legacy Shelf.

## Repetition and pacing
21. **Missions feel samey** (very common; MechWarrior 5 V, Daemon X Machina V, Hawken V). *Delight:* every wave is a different tabletop scenario on the same felt with props (a Jenga tower, a coffee cup, a rulebook ramp, a swishing cat tail as a hazard); a 3-second board-reset montage between waves.
22. **Boss fights feel like out-of-character puzzles** (AC6 V). *Delight:* bosses are painted miniatures brought by a rival customer, with a phase checklist on a card.

## Performance
23. **Content bloat and technical debt kill performance** (common; Helldivers 2 V, Scrap Mechanic V, Halls of Torment V). *Delight:* the table is the performance budget. Only fluorescent tubes light the scene, voxels are low-poly, projectiles pooled, and the limits are part of the fiction. *Ours:* the HD 4000 gate (p95 <= 33 ms) is exactly this.
24. **Long loading** (Daemon X Machina V, 40+ s). *Delight:* the garage-to-wave transition is a physical lid-flip with a 1-second whoosh; keep everything resident and hide loads behind the counter ding. *Ties to the roll-up animation.*

## Audio and feedback
25. **Combat lacks weight; hits get lost in noise** (common, BK; Deep Rock Galactic Survivor soundtrack V). *Delight:* every weapon sounds like its toy material (plastic click, rubber-band snap, dice rattle for crits, a bell for a kill); priority ducking; the shop's fluorescent buzz reacts to energy flow so overload is audible. *Needs sound, which does not exist yet (see `WISHLIST.md` G).*

## Difficulty and fairness
26. **Early spikes drive players off** (AC6 V). *Delight:* "Cat Mode" assist dial as a counter prop: the cat bats away N projectiles per wave. After two losses the shopkeeper offers a house rule (a free shield hex), with no shame text.
27. **Deaths feel unfair when the cause is unreadable** (very common, BK). *Delight:* a table-flip cutaway freezes the frame, circles the killer in red marker with a one-line cause ("Overheated: 3 hexes off the vent"). *Ours:* we already know which cube died and what hit it; the data is there.

## NPC dialogue and tips
28. **Unskippable, interrupting tutorials** (very common; Valheim's Hugin V). *Delight:* tips live on a Tip Jar and sticky notes; they appear on request or after the first failure at that exact mechanic; skip is one button; an "I know this" stamp silences a topic for good.
29. **Repetitive barks and a condescending tone** (common, BK; no direct source found). *Delight:* a bark pool with session memory so no line repeats; game-store banter ("In my experience...") instead of "Remember to..."; the cat interrupts long ones. *This is the Frank rework in `docs/FRANK.md`.*
30. **Text walls** (common, BK). *Delight:* tips are at most two lines plus one picture, laid out as a game card; longer explanations are a 3-second diorama demo on the counter.

## Monetization and access
31. **Pay-to-win and cosmetic gating in build games** (common; Robocraft V, MechWarrior Online V, Mecha Break V). *Delight:* nothing monetized inside the fiction; any cosmetics are shelf decor only and all builds are free to earn.
32. **Controller and accessibility gaps** (Scrap Mechanic V). *Delight:* full remapping at launch (the action map already supports it); a one-hand, large-button mode.

## Unresolved: needs discussion
- Decoupled aiming on a gamepad for new players: how deep versus how clumsy.
- How much of the energy-flow system to hide at first (onboarding versus depth).
- Whether Table Rules alone defeat the one-best-build problem, or a rotating tag-and-counter economy is needed.
- Monetization: no good delight idea beyond not doing it.

## Top five to act on first (the researcher's ranking, which I agree with)
1. Readable swarms (4, 5, 23): horde count plus performance is the most common failure across the sample.
2. Transparent shop RNG with lock-a-die (16-18).
3. Skippable, on-demand shopkeeper tips (28-30).
4. A starter-kit first garage session (11, 12).
5. Never-silent nerfs and a Legacy Shelf (19, 20).

## What the garage and room work already moves toward
- Roll-up transition (24), the shop room and fluorescent lighting (23, 25), and the Lego-like readable silhouettes (4, 5) are in the current queue.
- The Frank variants (`review/frank/`, stage 5) are the first try at 28-30.

## Already built from this list (2026-11-20)
- **#19 Table Rules:** every wave after the first draws a house rule (Glass Cannons: all damage doubled; Heavyweights: your damage halved; Sprint: everyone 30% faster), named on the HUD. Chosen from a seeded stream, so replays agree. More rules are one enum arm each.
- **#5 Shiny is mine, matte is danger:** your tracers are bright unlit streaks; enemy shots are fatter, matte, lit and dark red.
- **#28-30 Frank's tips:** a tested tip engine (never repeats a line, tag cooldowns, the "I know this" stamp that silences a topic), sticky notes in the garage, a tip jar on Y. See `docs/FRANK.md`.
- **#24 Transitions:** the garage hex plates roll up into the mech and back in 1.6 s, no loading screen.
- **#23 Table as budget:** the HD 4000 gate holds with the whole shop room and 12 enemies firing (p95 7-8 ms).
- **#9 Opaque energy flow (first step):** the garage inspector names whatever hex the cursor is over. Energy flow itself is not drawn yet.
