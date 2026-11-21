# Story bible, arc one

Working draft for your review. The beat-by-beat table is `docs/STORY_BEATS.md` (generated from `config/story/beats.json`). The look of the world is `docs/WORLD_STYLE.md`; the corporations are `docs/CORPS.md`.

## The rule that governs everything
**The shop is the whole stage.** The collapse outside never comes in except as hints: a window colour, a poster, a line on the radio, a prop, a fine-print footnote. Nothing grim is shown on screen. No beat is allowed to explain the premise by itself; a beat only adds one more piece, and the player assembles the rest. Arc one ends on a question (wave 150), not an answer. The story continues past 150 in later arcs.

## Premise, in the fiction
- Outside the shop the world is choking under a cyberpunk-style collapse: bad air, shuttered streets, billboards instead of sky. People live and travel in rectangular protective suits (bells). They keep them on indoors from habit. The built world assumes it: foot pedals, trays, tongs on stands, pneumatic tubes. Nobody is shown with arms; whether there are arms inside a bell is never shown. Robots have arms, which is why robots are interesting.
- The pixbots and voxbots are not toys. The leagues are training environments for autonomous weapon systems. Self-improving systems hit a ceiling: they get very good at what has been tried, and stall. The thing that is not stuck is a very large number of children, each trying to break the system and each rewarded for it. The makers collect telemetry on every build, and on each other's.
- The makers are subsidiaries of military contractors. The ownership is hidden in red tape: shell organisations, marketing, fractional sales of data and equity. The connections exist and are human, but nobody can see them from any one position.
- **The in-fiction argument (a character's opinion, never a UI fact):** machines should learn on their own, which is true and important, but only about things that have been tried or can be assembled from knowledge. Frank's belief is that nothing is as inventive as a billion kids trying to break something with a good reason to. The game never states this as settled truth.
- **The game connection (checked against G):** G's enemies evolve and are rewarded for player and ally damage (`Status.md` "near-peer difficulty"). In the story that is the Trainer learning from you. Waves get harder because the opposition is learning from your builds. This explains the escalation and is the first real reveal (beats 85, 100, 135).

## Cast
- **Frank.** Runs the shop. A diving-bell suit in blue, hums and hops when he talks. Warm, wry, a craftsman. Used to be senior in the telemetry division of Prime Circuits, saw the cross-maker data, understood it, and left. Keeps a shop because a shop is a place where kids bring their ideas where he can see them, and he can warn without being able to prove. He tips off the player by craft advice, never by lecture.
- **Major Tom, the cat.** Wears a small space suit (the strangest hint in the shop, never explained). An event generator and a witness. Jumps onto the table on harder difficulties (`docs/DIFFICULTY_AND_CAT.md`); knocks the badge off the shelf (wave 75).
- **The Trainer.** The shop's coaching AI (already in G). Cheerful, helpful, and the thing the data feeds. It does not know it is bad.
- **The Quiet Detail.** Tall, dark, visored bells from the Concordat Procurement Office. They inspect and watch; they are polite. Never threatening on screen.
- **The eight makers** (G's seven plus Heartwood Biologics, the elves-and-ents maker). See `docs/CORPS.md`.
- **Regulars.** G already has Silas, Arthur and others (`config/cutscenes/shop_*.json`); the scenes use G's named competitors. They become the kids whose seats empty late in the arc (wave 120) without anyone saying why: Silas, who opened the black market at wave 30, is the first to be "moving up" (wave 115).

## The reveal ladder (hint level per act)
1. Bells and no arms as normal life (act one).
2. The air is a topic; the shop has an airlock mood; posters tell you to stay cheerful (act two).
3. Men in black bells; the standing man; inspections; locks on doors (act three).
4. Telemetry is shared without asking; rivals copy your builds; Frank's badge (act four, first half).
5. The waves are learning from you; the ownership diagram loops; contracts assign your data (act five).
6. What the leagues are for, and the graduates' placement; the player lays the evidence out (act six). Stop at the question.

## Pacing and delivery
- Every fifth wave is a cinematic (30 beats, decided 2026-11-21): six at the act doors (25, 50, 75, 100, 125, 150) and 24 scenes of 20 to 40 seconds between them, all skippable with a click: parents, bracket set-ups, Silas and the black market, tutorials, and one visit from each maker's rep. See `docs/STORY_SCENES.md`.
- A beat queues when its wave is cleared and plays when you next leave the garage. Skipping the garage, dying or sprinting past loses nothing.
- Between beats the world drifts: the window sky follows the act, the era weight of the terrain shifts with wave (more worn), the shop props change.
- Difficulty is a sawtooth, not a ramp: build up, a boss every fifth wave, a breather wave with a story beat and a house rule that changes the problem. The story is the breather's reward.

## Resolved with you
The eight corporations are G's seven brands plus Heartwood Biologics (added 2026-11-21). You pick one at the start for your starter bot's look and a signature tile, and G's wave-125 sponsorship becomes a formal contract (the beat at 125).

## Decided since
- **Players discover most of it themselves.** Frank slips sometimes (a half-sentence he corrects, tagged `slip`, at most one per act, 8 lines in `config/story/beats.json`). Each maker's rep visits once (waves 40, 65, 70, 80, 90, 110, 120, 130), each with their own mood and their own quasi-protection squeeze (`docs/STORY_SCENES.md`), and hints on purpose or by accident.
- **Currencies:** one money (prize money, paint, body kits, component shop, black market, marketplace) and one Scrap (component and tile upgrades).
- **Eight archetypes, one per maker** (`docs/CORPS.md`): tactical, western mecha, real-robot (snipers), kaiju-tech (stealth), deco (AWACS and subunits), industrial (power and repair), super-robot (big finishers), fantasy nature (Heartwood: elves and ents, regrowth). Names by vibes.
- **Arc one ends at wave 150 on a question.** The story continues past 150; no conclusion is written.

## Left open (not blocking)
Whether there are arms inside the bells (never shown; keep it open); what arc two is about.

## The reps' leverage (2026-11-21)
The makers' reps are salespeople with no off switch. Friendly while their tiles sit on Frank's shelves in numbers; the moment a shelf is empty (he is not buying) or sold out (he "didn't buy enough") they get quietly menacing, because to them an empty gap is a rival's tile. It is not quite a protection racket: nothing is demanded outright, no threat is spoken, and Frank is never hurt on screen; the pressure is the politeness and what is implied about a shop that is "unsupported". It is one of the darkest elements that plainly show in the cinematics, and it tells the player who the makers really are without a single plot sentence. Frank's response is to order more and not talk about it. Not built yet: the shelf stock itself (a per-maker count on the shop shelves that the beats at 90 and 120, and later visits, read to choose the scene).
