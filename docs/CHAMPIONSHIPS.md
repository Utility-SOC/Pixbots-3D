# Championships (the user's design, 2026-11-25)

Written down as the user said it, then what it means for the build. Nothing here is built yet. Open questions are at the end; do not guess them (EXEC_PLAN rule 8).

## What the user said
- The championships are **six different leagues**. They come up as **part of the regular gameplay** and are **cutouts** (they cut away from the wave run, like a cutscene, and cut back).
- A tournament happens **every 25 waves** and **does not advance the wave number** (wave 25 is fought, the tournament runs, the next wave is 26).
- The player is set against **named characters in a bracket**.
- **Triple elimination, and there are no lives inside a match** (the user, later the same day): a match is decided by **a kill** (not a blow-up of any part: a *kill*, the opponent's core destroyed, as the waves count a kill). Arthur kills you once and that is one of your eliminations. A single kill is enough: there is no second chance inside the match.
- **"Bumped down" means bumped into the losers' bracket.** There are **two levels of losers' bracket**: the first elimination drops the player from the winners' bracket to the first losers' level, the second to the second losers' level, the third is out (that is what triple elimination is). A player who keeps winning the losers' brackets can still reach the final from below.
- **The losingest loser gets nothing.** The higher the player comes in, the better the prize: a **tile**, a **component**, and for **first place a bodykit** (the champion kits of P3.10).
- The named characters' bots are **a little h4x**: a little hacked, tuned past what a normal enemy of their league could be.
- **Each character's bot matches their theming**: their paint job, and their body kit, are theirs (Dan's is a barbarian's, Hrothgar's is Heartwood green and bark, Evan's is dark and cowled, and so on). This needs paint v2 (P3.12: four colour channels that also recolour body kits) so a character's scheme is data, not a special mesh.
- Frank, Dan, Evan and Hrothgar **only show up at the tournament after the Mythic tournament**.
- The user does not remember how many named characters there are.

## What the repo already has
- The cast and their looks: `docs/CAST.md`, `crates/pixbots_app/src/cast.rs`. G's regulars (Leo, Luna, Declan, Vance, Zane, Chloe, Sammy, Beatrice), the others (Arthur, Grog, Rudy, Professor P., Maya, Jin, Rex), and G's **Elite Four: Dan, Evan, Hrothgar and Joe** (Joe has no figure yet). Frank is the shop owner, not one of G's Elite Four.
- The story already points at this: wave 85 "Copycat" (Rex, Declan reads out the draw, Rex meets the player in round two) and wave 135 "Your Own Name" (Hrothgar and Dan discuss the finals draw; Evan is "evaluating the venue"). Story beats are every 5 waves, with cinematics at multiples of 25 (`docs/STORY_BEATS.md`, `config/story/beats.json`).
- Leagues by displacement is already a user decision (P4.4): a bot's class decides which league it may enter, by volume. Mythics get a full arena; the shop has friendly standings tables.
- Pixbots-G has `BotLeague`, `Tournament`, `RunCard`/`ChampionCard`, `BossRush` (`docs/G_GAP_ANALYSIS.md`): the shape to read before building, not to copy in size.
- 25-wave cadence over the 150-wave arc gives exactly six tournaments (waves 25, 50, 75, 100, 125, 150), which fits "six leagues".

## What it means for the build (proposed)
1. **A `Tournament` mode in the sim and director,** entered when a wave numbered a multiple of 25 is cleared and left when the bracket ends; the wave counter does not move (a flag on the director, `Phase::Tournament`, with the next `start_wave` giving wave n+1). The continuous-waves breather (5 s) is replaced by the tournament cutout at those waves.
2. **A bracket** (pure, deterministic, seeded, in its own crate or module): entrants (the player and named characters), triple-elimination rules (each match ends at the first kill; losing one costs one of the player's three eliminations; three levels: the winners' bracket and **two levels of losers' bracket**; out at the third elimination), the draw, who meets whom next, final placement. The player's bot being **killed** (its core destroyed; inside a tournament the 3-lives rule and the 3 s reboot do not apply) loses the match, and the bracket moves the player down a level or out.
3. **Named characters** as data, not code: a character sheet (P3.11) plus a **bot recipe** (the procedural generator of P2.13 with a character's role, maker, **paint scheme and kit** and a "h4x" tuning knob: damage and routing a little past the league's norm, a few extra tricks). Different leagues use different pools; Frank, Dan, Evan and Hrothgar are only in the pool of the tournament after the Mythic one.
4. **Prizes** by placement from a table (data): last place nothing; better placement a better tile, then a component, first place a **champion bodykit** (P3.10).
5. **The cutouts**: each match is introduced and closed by a short scene in the shop or on the arena (the cutscene player; scene files authored in the P3.11 tool), the bracket shown on a board (the HUD or a shop standings table).
6. **League eligibility** by displacement (P4.4): the player may enter the league their bot's displacement allows, or a smaller one (**open question**).

## Open questions (the user's to answer)
1. **Which six leagues?** Names and classes. Proposal: five displacement classes (Common, Uncommon, Rare, Legendary, Mythic) and a sixth, the champion's league (the Elite Four), so "the tournament after the Mythic one" is the sixth at wave 150. Or six displacement classes with the Elite Four as a seventh event? (Then there would be a seventh tournament at wave 175, past the 150-wave arc.)
2. **How many named characters, and who?** The roster above has 15 regulars and others plus the Elite Four. Does each league have its own cast, or do characters move up through the leagues? Is Frank in the Elite Four (you said Frank, Dan, Evan and Hrothgar), and what happens to G's Joe?
3. **What is a match?** It ends on a kill. One bot against one bot on a table (like the waves, but a duel); or the player against a small squad; and how long (a time limit, as in G)?
4. **How big is a bracket?** (8, 16?) and is it one match per tournament visit or the whole bracket in one go?
5. ~~What does "bumped down" do?~~ Answered: into the losers' bracket, which has two levels (winners' bracket, losers' level 1, losers' level 2, out). Still open: what the player sees (a board), and whether the *opponent* being killed first ends the match the other way (the player advances): assumed yes.
6. **Prizes by placement:** how many places win a tile, a component, a bodykit; which champion kit the first place gives (a different one per league, one per maker?).
7. **Do the tournaments repeat after wave 150** (the story continues past 150), and does the player have to enter?
8. **May the player change the bot between matches?** (the garage is open between them, or the build is locked for the bracket).
