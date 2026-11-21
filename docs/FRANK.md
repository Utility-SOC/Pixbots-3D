# Frank (the shopkeeper): diagnosis, tip engine, and voice

Sources: an audit of Pixbots-G's `config/dialogue.json`, `docs/VOICE.md`, `docs/WORLD.md`, `docs/STORY_SCRIPT.md`, `DialogueManager.gd` and the cutscene JSON (read only), and the player-complaint research in `docs/DREAM_GAME.md`. Nothing in G is edited.

## What is wrong with Frank today (G)
1. **The voice drifted.** `VOICE.md` says warm, wry, dry understatement, affection for the player, never explaining game numbers, lines under about 140 characters. The long legacy lines in `STORY_SCRIPT.md` break all of that: they are a bitter small-shop owner complaining about customers, stall decks and Corp legalese. The two voices do not match, and the second one is the less likable.
2. **Almost no tips.** About 190 intermission toasts, nearly all anecdote ("X happened, I did Y, funny how that works"). Real advice lives in a handful of tutorial steps and the wave 5, 10 and 15 cutscenes.
3. **Random, not situated.** Lines are drawn from shuffle bags by wave bracket (early, mid, late) with no idea what you just did. The review doc itself flags it ("tag lines by context").
4. **The best tips are templates.** `SquadDirector.get_intel_line` and `get_debrief_line` build lines from live telemetry ("The Trainer just logged all 8 Fire kills. It will remember."). They are the most useful and the most in character, and they fire rarely.
5. **Repetition.** "I lost my first twenty matches" appears in three places. The cat is re-explained ("it's on the paperwork") every time. The scrap bin, vending machine, chalkboard, east wall and kettle recur constantly.
6. **The Black Market has one line**, a paragraph of exposition about Silas, shown every visit.
7. **Placeholder staging.** A blue rectangle talks over a static backdrop, with no audio, no camera and no expression.
8. **Real-world rule violations.** The "unmarked van" thread is meant to be sideways subtext; some lines state it outright.

## What players hate about shopkeepers and tips (from `DREAM_GAME.md`, items 28-30)
Unskippable and interrupting tutorials; repeated barks; condescension ("Remember to..."); text walls; tips about things you already know; tips that arrive after you needed them.

## The Frank design in one page
**Who he is.** Frank runs the shop, has for nine years, and is genuinely fond of the people who sit at his table. He is tired in a good way, honest about it, and proud of you without saying so. He gives advice the way a craftsperson does: about the work, never about numbers. He never mocks a loss. He is funny because he notices small things, not because he is bitter. The cat is the only one in the shop who gets to be rude to him.

**Rules of the voice** (checked on every line):
- At most two short sentences, one idea. A tip is two lines plus at most one picture.
- Craft and tabletop metaphors; no game-system numbers, no "you should".
- Never states the same anecdote twice in a session (see memory, below).
- The Corp, the Trainer AI and the van stay sideways: a raised eyebrow, never an explanation.
- "Nothing grim." (G's standing rule.)

**The tip engine** (design; implementation comes after you choose a voice):

| Part | Behaviour |
|---|---|
| Situations | Tags raised by the game: `first_garage`, `garage_return`, `power_loop` (a loop in the grid), `no_weapon_mount`, `overweight` (the mobility penalty bites), `after_death_core`, `after_topple`, `first_boss`, `wave_clear`, `black_market_open`, `black_market_sold_out`, `idle_garage_30s`, `cat_on_table`, `first_nuke`, ... |
| Priority | Contextual tip > recent-failure tip > banter. Banter only when nothing else applies. |
| Cooldowns | Per tag and global: nothing twice within a wave, never two lines back to back. |
| Memory | Session memory of every line spoken. A line is never reused in a session. A saved "seen" set across sessions so veterans hear fewer tips. |
| On request | A Tip Jar on the counter: click it for the best tip for your current situation. Tips never interrupt play; in the garage they appear as a sticky note near what they are about. |
| After failure | The first time you fail at a specific mechanic (die to a core hit, topple, overweight), the matching tip appears once, after the failure, never before. |
| Skip | One key skips any line. The "I know this" stamp silences a topic for good. |
| Length | Two lines and one picture. A longer explanation is a 3-second diorama demo (Frank's hand moves hexes on the bench). |
| The cat | Interrupts long ones. A long line gets cut off by the cat; that is the joke and it keeps lines short by design. |

**Telemetry tips.** Keep G's idea: lines built from what the game actually saw ("Your spine took the hit. Legs are a lot of work to carry."). They are the best writing in the system and should fire often, not rarely.

**Built (2026-11-20):** `crates/pixbots_build/src/frank.rs` (engine, tested) and `--frank a|b` in the app (sticky notes, Y tip jar, U stamp). Triggers wired so far: first garage, wave cleared, death, legs lost, first nuke. Not yet: the telemetry tips, the Black Market lines, the diorama demos.

**Data format** (a plain JSON file in this repo, `config/frank_lines_a.json` / `_b.json`; the full bank is written after you pick): `{ "tag": [ { "id": "...", "text": "...", "needs": ["topic"], "picture": "optional" } ] }`. Lines carry the topic they teach so the stamp can silence it.

## Black Market (the other half of Frank)
Today: one line, always. Proposed: the market is Silas's glass case, and the banter is what is *in* the case. Each rotation has a theme line and each item has its own line (what it is for, what it forbids, how it can go wrong). Sold-out and returning visits have their own lines. Items are described by what they do to a build ("oversized grid, no amplifiers"), never by a price table.

## The two voices (variants for you to choose: F-A or F-B)
- **F-A, the mentor.** Warm, deadpan, small-business tired. Tips are craft advice. Calm.
- **F-B, the league-night host.** Harried, affectionate, running the Friday league. Tips are rulings and house rules. Faster, funnier, more chaotic, a little anxious about the Trainer.

Frank (and every other figure) is a rectangular protective suit, a diving bell with a window and two eyes behind the glass, that hums with a tiny vibration and hops while talking (story: everyone wears one; the reveal comes later).

Samples of each (14 lines and three scenes) are in `review/frank/F-A.md` and `review/frank/F-B.md`. The first garage scene exists in both voices as playable cutscene files: `config/cutscenes/frank_garage_a.json` and `frank_garage_b.json` (run with `--cutscene PATH`).

## 3D translation of the cinematic style
G's cutscenes are 2D: letterbox bars, a typewriter crawl, procedural pixel-bot actors sliding in and out over a drawn backdrop, only shake and flip as effects, no audio. In 3D the same stack becomes:
- **The shop as a diorama set.** The counter, register, slatwall and shelves built from boxes (`scenery.rs` already builds shelving, posters and a drop ceiling), lit by the fluorescent panels. Frank is a voxel figure behind the counter: a Lego-like bot with an apron, a mug, and a head that tilts when he talks.
- **Shot cameras** instead of slides: a slow dolly across the counter, a low angle over the table looking up at a mech ("the mini's-eye view"), and a lingering two-shot. One shot per line group, set by the scene file (`shot`), default a gentle push-in.
- **Same JSON.** The pilot reads G's scene format (`enter`, `move`, `exit`, `say`, `shake`, `flip`, `wait`) so the 27 existing scenes can play without rewriting, and adds optional `shot` and `cam` commands.
- **Letterbox, dialogue box, typewriter** unchanged; text in the stroke font, which now has lowercase (small caps) and punctuation.
- **The cat as an event.** In 3D she can walk across the actual table, and a paw can knock a die off the edge. As a hazard she is a joke: one slow swish across a lane, readable and never lethal.
- **Audio** (later): the shop hum, the kettle, the register ding, a typewriter tick under the crawl. Sound does not exist in the engine yet.

## Story vibes to carry over (and what to leave)
Keep: the shop as a place you belong, the Trainer as an over-polite AI, the Corp as a distant sponsor, FightShovel 1920 as a running joke, the chalkboard of kills, the cat. Keep the tonal rule: nothing grim.
Leave behind: Frank as a ranter, the long anecdotes, the explicit dystopia lines, Grog's third-person speech (flat stock gag), mechanics lectures in cutscenes.
Add: the tabletop scale as comedy (a mech the size of a 28 mm miniature, a die the size of a house), the shop's room visible around the table, the cat as weather.
