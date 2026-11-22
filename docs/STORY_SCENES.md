# The cinematics: one every five waves (decided 2026-11-21)

Every fifth wave plays a cinematic (30 in arc one). Six are **door** scenes (waves 25, 50, 75, 100, 125, 150); the other 24 are **scenes** of 20 to 40 seconds, all skippable with a click. A beat queues when its wave is cleared and plays when you next leave the garage (`docs/STORY_BIBLE.md`). Frank is not central to every one: the kids, parents, reps and Silas carry many of them, and the cast is Pixbots-G's own (`Pixbots-G/docs/STORY_SCRIPT.md`: the Regulars Arthur, Beatrice, Grog, Leo and Luna, Rudy, Professor P., Zane, Chloe, Vance, Maya, Declan, Jin, Sammy and Rex; the Elite Four Hrothgar, Dan, Evan and Joe; Silas the shady kid).

## What is where
- **tutorial** (4): 5 Opening Day; 20 Paint Shop; 45 Dress Code; 60 New Tiles
- **parents** (3): 10 Safe Hands; 95 Parents' Evening; 140 Visiting Day
- **silas** (3): 15 Fresh Air Mints; 30 The Glass Case; 115 Moving Up
- **door** (6): 25 Closing Time; 50 The Inspection; 75 The Badge; 100 The Ledger of the Trainer; 125 The Contract; 150 The Ledger
- **bracket** (6): 35 The Bracket Sheet; 55 Standings; 85 Copycat; 105 Tender Notice; 135 Your Own Name; 145 The Last Seat
- **rep** (8): 40 Distributed By; 65 Shared Without Asking; 70 Shutters Next Door; 80 Fair Play Notice; 90 A Shelf Is a Promise; 110 The Warden; 120 Fewer Chairs; 130 Graduation Placement

- **Parents** (10, 95, 140): grateful, anxious parents thank Frank for keeping their kid safe from "everything going on out there"; the thanks sours across the arc (the programme, then the whole shop full of parents under a billboard sky).
- **Bracket set-ups** (35, 55, 85, 105, 135, 145): kids at the qualifier sheet and the draws, Frank at the edge. Bracket talk carries the hints (the poster, the standings read like a football league, the copied build, the tender notice, the telemetry file, the owner who must close out the bracket).
- **Silas** (15, 30, 115): a kid who sells candy on the playground and installs "a thing for calculators", which is as shady as it gets. 15 he offers to improve the mint jar; 30 he opens the Black Market glass case and walks you through it (stock rotates every ten minutes, you pay prize money, parts are stronger and a bit cursed, no warranty, he buys spares); 115 he is "moving up" into Prime's programme and the case becomes Frank's. At 120 his seat is empty (Prime's rep scene).
- **Tutorials** (20 paint, 45 body kits, 60 new tiles; 30 the black market): taught by the kids in character, short, in the shopkeeper's voice, never explaining what the UI already shows.
- **Reps** (40, 65, 70, 80, 90, 110, 120, 130): one visit per maker, see below.

## The eight reps: a different squeeze each (`config/story/reps.json`)
Each visit has three scenes that follow the maker's shelf bay (`SHOP_SHELVES.md`): **friendly** (bay healthy; the squeeze shows only in what he lets slip), **not stocked** (bay barely stocked: "where is my maker?") and **sold out** ("you didn't buy enough"). Quasi-protection-racket rules: polite, quiet, nothing violent, nothing grim shown; the cold eyes are the only costume change (`WORLD_STYLE.md`). The visit always fills the bay afterwards.

| Wave | Maker | Class | Mood | Approach | The squeeze |
|---|---|---|---|---|---|
| 40 | Farsight | Spotter | Breathless and delighted, always looking past you at the shelf; the friendliest face in the building. | Compliments built from things he has watched: counts, angles, the view from the street. | Observation. Every gap on the shelf is a photograph; he keeps a lot of photographs. The menace is being watched, never touched. |
| 65 | Keeneye | Croupier | Silky, amused and teasing, a dealer who has already seen your cards and thinks that is funny. | Bets, odds and tells; everything is a friendly wager. | The house keeps the books. He knows what you sold, who held, who sat out a hand; the menace is a ledger that is always slightly ahead of you. |
| 70 | Gridwork | Conductor | Flat, procedural and courteous in the manner of a recorded announcement; never raises his voice because nothing is ever personal. | Policy language: draw, load, fault, connection. He apologises in advance for what the system will do. | The utility. A shelf is a circuit; an unloaded circuit is isolated, and the shop across the street already was. The menace is the lights, reported as routine. |
| 80 | Velocity | Marshal | Loud, quick and sunny, a coach who calls everyone champ and has never once waited for an answer. | Pace and momentum; every sentence is a race, and the league's new fair-play rule is a stopwatch he is happy to hold. | The timetable. Trucks stop where people are fast. A slow shelf is a stop that gets rerouted, and he is cheerful about physics. The menace is the delivery that quietly does not come. |
| 90 | Aegis | Knight-errant | Formal, grave and courtly, a bodyguard who is sincerely sorry about what he is about to protect you from. | Chivalry and duty; he speaks of promises, frames and cover, and corrects himself when he says too much. | Protection, the oldest one: the shelf is a promise, a stocked shelf is under his cover, and lots of things fall over without a good frame. He never threatens; he worries aloud. |
| 110 | Heartwood | Warden | Gentle, patient and pastoral; speaks slowly, as if to something that is growing, and is never in a hurry because the ground is on his side. | Gardener's words: roots, seasons, beds, tending; a conservation trust that is only ever looking after things. | Tenure. The trust owns the land under the street, and the shuttered shops across the road are what a bare bed looks like. The menace is that nothing is ever taken: things are simply reclaimed. |
| 120 | Prime | Foreman | Blunt, gruff and tired, a site foreman who respects work and has no patience for anything else; talks to Frank like a subcontractor. | Quotas, schedules and job sites; no flattery at all, which is its own kind of menace. | The quota. Volume is the job: an unfilled shelf is a hole in the schedule, and holes get filled by whoever turns up with a shovel and a contract. He is also the one who knows where the pilots went. |
| 130 | Shadow | Warlock | Theatrical, silken and glamorous, a gala host who adores everyone and keeps a very lovely guest list. | Reputation and patronage: names, galas, introductions; everything is a compliment that could be withdrawn. | The name. The Foundation places young pilots and makes careers; a good name opens every door and a bad one closes the street. The menace is being quietly left off the list. |

## Features the scenes teach
A tutorial scene needs its feature in the game, so the beat carries `requires` (`paint_shop`, `black_market`, `bodykit_picker`, `editor`, `sponsorship`). Until the feature exists the beat shows its one-line note instead of the scene (`--story-features all` plays everything, for review; `--story-beat WAVE` always plays the scene). Today `bodykit_picker` (the garage's K key), `editor` (on by default) and `paint_shop` (once the shop is open) are on. Beat 20 (paint) plays now that the paint shop exists (it opens at wave 20; `docs/PAINT.md`). Beats 30 and 115 (black market) and 125 (sponsorship contract choice) still wait on their features.

## How to edit
Edit **`config/story/scenes.json`** (the 22 non-rep scenes: cast, steps) or **`config/story/reps.json`** (the reps), then run `tools/story_scenes.py` / `tools/rep_scenes.py`; the generated `config/cutscenes/story_<wave>.json` and `rep_<maker>_<scene>.json` are checked for staleness by `tools/validate_story.py`. The beat table (`config/story/beats.json`, mirrored in `STORY_BEATS.md`) carries each scene's title, hint level and summary.

## Not done
Every named kid, the parents, inspectors, Silas, the Trainer and the radio have a signature figure (`docs/CAST.md`); Frank is the plain bell and Major Tom a bell stand-in. The act-door scenes are first drafts. Scenes do not yet react to the player's build or choices.
