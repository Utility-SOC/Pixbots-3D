# Championships (the user's design, 2026-11-25)

Written down as the user said it. Nothing here is built yet. What is still open is at the end; do not guess it (EXEC_PLAN rule 8).

## The design

**When and what.** A tournament comes up in the regular run **every 25 waves** and **does not advance the wave number** (wave 25 is fought, the tournament runs, the next wave is 26). It is a cutout from the wave run. Tournaments **continue after wave 150** (150 is just a reasonable bite-sized end for the first stretch; the story will continue past it too).

**The tournaments (answered 2026-11-25): eight, one per brand.** A tournament is a league, and **each is sponsored by one of the eight brands, in the order of the new-game maker screen** (Farsight, Aegis, Shadow, Velocity, Keeneye, Prime, Gridwork, Heartwood: Heartwood last). The rarity **climbs to Mythic and stays pinned there**, and **two bonus tournaments sit before the Grand Championship, which is pushed out to wave 200**:

| # | Wave | League | Sponsor |
| --- | --- | --- | --- |
| 1 | 25 | Common | Farsight Optics |
| 2 | 50 | Uncommon | Aegis Dynamics |
| 3 | 75 | Rare | Shadow Systems |
| 4 | 100 | Legendary | Velocity Works |
| 5 | 125 | Mythic | Keeneye Sensing |
| 6 | 150 | Mythic (bonus) | Prime Circuits |
| 7 | 175 | Mythic (bonus) | Gridwork Distribution |
| 8 | 200 | **Grand Championship** (Mythic) | Heartwood Biologics |

The **Grand Championship** is where **Frank, Dan, Evan, Hrothgar and Joe** appear and compete (answered: Frank and G's Joe both compete there; Joe has no figure yet, a task for the P3.11 tool). Tournaments continue past wave 200 (see the open question). The six-to-eight change also means the story's first 150 waves hold six tournaments (the bonus Mythic one at 150 closes them) and the Grand Championship comes after the first arc.

**Who is in it.** **Everyone is in every league, except the Grand Championship's own five** (Dan, Evan, Hrothgar, Frank and Joe do not appear until the Grand Championship; there everyone is in). The bracket is **all the named characters**: the people who exist in the cinematics and the character roster (Silas, Arthur and the rest: `docs/CAST.md`, `cast.rs`). That is about 25 competitors (the eight regulars Leo, Luna, Declan, Vance, Zane, Chloe, Sammy, Beatrice; Arthur, Grog, Rudy, Professor P., Maya, Jin, Rex; Silas; the six new ones: Cosplayer, Coach, Preppy hall monitor, Marching-band kid, Influencer, Tiny kid with a huge bot; and, in the champions' league only, Dan, Evan, Hrothgar and Frank), plus the player. Parents, inspectors, the Trainer and the radio are not competitors.

**Seeding.** By the results of the previous tournament: the winner fights the lowest loser of the previous tournament, and so on down the list. **The first tournament is seeded randomly with Arthur at the top.** The bracket's size is simply **how many characters there are** in that league plus the player (about 23 in the seven tournaments before the Grand Championship, about 28 in it); a count that does not fill a round gets **byes, which go to the top seeds**, as in a normal bracket.

**A match.** A match is **a round, a "wave", of one named character against the player**, with **no time limit**. The player does **not** play every character every tournament, only the ones the bracket puts against them. **A match is decided by a kill** (the opponent's core destroyed): there are no lives inside a match (the 3-lives rule and the 3 s reboot do not apply); Arthur kills you once and that is the match, and one of your eliminations.

**The matches the player is not in** are decided **semi-randomly**, with one rule: **Arthur is always in the top half** (he buys all the best components and hex tiles, so he is always maxed out, the best of the league).

**The bracket: three brackets, triple elimination.**
- The **winners' bracket**, then the **losers' bracket**, then the **losers of the losers' bracket** (the "loser-loser" bracket).
- The losers' bracket **does not start until the first round of the winners' bracket (the overall bracket) has been played**, and the loser-loser bracket does not start until there are losers from the losers' bracket.
- **Triple elimination:** one defeat drops a competitor from the winners' bracket into the losers' bracket, a second into the loser-loser bracket, and a third is out. ("Bumped down" means into the losers' bracket.)
- **The winners of the losers' bracket and the loser-loser bracket can get back into the winners' bracket.**

**Entry.** The player is **automatically entered in every tournament**, and plays **at least 3 matches** (one for each of the three brackets: a player knocked out of the winners' bracket still plays in the losers' and the loser-loser brackets, up to the third elimination).

**The board.** The player sees the bracket on a **board in the game's shop**.

"League" and "tournament" are used interchangeably here: a tournament is a league.

**Prizes (the user's table, 2026-11-25).** **Everyone gets the signature tile from the tournament's sponsor** (a participation prize), and **every place wins something except the character or player who loses every match they are in** (who gets nothing). By **final placement**:

| Place | Prize |
| --- | --- |
| 1st (the champion) | **the champion kit of that tournament** (one per tournament, in its sponsor's brand and the league's rarity; cosmetic only; the only champion kit there is) |
| 2nd | a **fully built backpack** (one of the backpack kits of P3.10) |
| 3rd | a **partially filled backpack** |
| 4th | an **empty backpack** |
| 5th | a **kitted-out arm** |
| 6th | a **less kitted arm** |
| 7th | a **kitted leg** |
| 8th | a **less kitted leg** |
| 9th | a **kitted head** |
| 10th | a **less kitted head** |
| 11th | an **empty arm** |
| 12th | an **empty leg** |
| 13th | an **empty head** |
| 14th and below | **no components**: hex tiles only, and the signature tile |

Below 13th the tile's quality follows the bracket the competitor ended in, as the user said earlier: **losers' bracket: a tile one rarity above the league** (a Common league pays an Uncommon tile); **loser-loser bracket: a tile of the league's rarity**. The earlier rule that the winners' bracket gets "at least a component" is now the table above (the first thirteen places are components). Places 1 to 13 also get the tiles of their bracket.

**What the component levels mean** (answered): the prize components come with **hexes** (tiles) at three levels. **Empty** is the component with **no hexes**. **Partially kitted / partially filled** is **the minimum tiles needed to make it basically work**. **Fully kitted / fully built** is **a well-built component, blinged out for its rarity level**. (The kits themselves are the sponsor's body kits of P3.10.) The component's rarity is the league's.

**Locked build.** On the **spicy and upper difficulties (Hard, Why Are You Doing This To Yourself)** the player's bot is **locked for the whole tournament**: no garage between matches. (On the lower difficulties the garage between matches is allowed: my reading, to confirm.)

**The characters' bots** match their theming (paint job and body kit; paint v2, P3.12), and are **a little h4x**: tuned a little past what a normal enemy of their league could be (P2.13 gives them a recipe with a tuning knob).

## What the repo already has
- The cast and their looks: `docs/CAST.md`, `crates/pixbots_app/src/cast.rs`.
- The story already points at this: wave 85 "Copycat" (Rex meets the player in round two) and wave 135 "Your Own Name" (Hrothgar and Dan discuss the finals draw) (`docs/STORY_BEATS.md`).
- Pixbots-G has `BotLeague`, `Tournament`, `RunCard`/`ChampionCard`, `BossRush` (`docs/G_GAP_ANALYSIS.md`): the shape to read before building, not to copy in size.
- The paint system, the kits and the enemy seam that the bots need are P3.12, P3.10 and P2.13.

## Build order (once the open questions below are answered)
1. **The bracket as a pure, seeded, tested module** (no GL, no sim): competitors with a rating, the three brackets and their start rules, the draw and seeding from the last result, Arthur in the top half, semi-random results for matches without the player, the re-entry of the losers' winners, final placement, and the prize class of every place. Property tests: nobody is eliminated before a third defeat; every place but the one who loses everything has a prize; Arthur is in the top half in every draw; a replay of the same seed is identical.
2. **`Phase::Tournament` in the director**: the wave counter holds, the continuous-waves breather becomes the tournament cutout, a match is a wave against one named character with the kill rules above.
3. **Named characters as data** (character sheets from P3.11, recipes from P2.13: role, maker, paint scheme, kit, h4x knob), one pool per league.
4. **The prize table** and the grand prize (the champion kits of P3.10).
5. **The shop board** (the bracket drawn on the shop wall) and the **cutout scenes** (authored in the P3.11 tool).
6. **League eligibility** (which league the player enters).

## Still open (the user's to answer)
1. **After wave 200: ANSWERED (yes).** The eight sponsors repeat in the same order with the leagues pinned at Mythic, and the Grand Championship returns every eighth tournament.
2. **The story's wave-135 "finals draw": ANSWERED (2026-11-28).** Move it closer to wave 200. It is not awful if the Grand five show up
   earlier anyway: they play a tabletop game with Frank after the shop closes.
3. **Locked build: ANSWERED (2026-11-28).** Yes: the bot is locked for the tournament on Hard and up; on the lower difficulties the
   garage is allowed between matches.
4. **League entry by displacement: ANSWERED (2026-11-28; the numbers 2026-11-29).** A **displacement budget** per tournament keeps full
   Mythic bots out of the early tournaments. The rule for the numbers: **each tournament's budget fits a bot whose every part is the
   league's rarity, with the torso (chassis) one rarity higher**: the first (Common) fits all Common plus an Uncommon chassis; the second
   (Uncommon) all Uncommon plus a Rare chassis; and so on (the Mythic leagues: all Mythic). **Built 2026-11-29, revised the same day with the user** (`pixbots_build::displacement`):
   displacement is **physical volume** (the cubes a bot's parts are laid out in). A league's budget is the largest generated part of every
   slot at its rarity plus the room of the largest torso a step up (Common: 208 cubes); a player with more compact parts can spend the
   room elsewhere (a head and an arm instead of a backpack). Every generated full-Mythic bot is over the first league's budget and every
   full-Common one under it (tested). Sizes come from a stored table (`TABLE_DATA`; re-measure with the ignored test
   `measure_table_and_compare` after changing the part generator). Caveat: the hand-made "Mythic" test builds are Common-shaped and fit
   the Common league; a very compact all-Rare bot might too. A bot over budget waits in the garage to swap a part down; a player who
   cannot make it fit from what they own (or presses Enter) is **saddled with the spares**: bare parts from different makers that fit,
   with copies of all their own tiles put in the haul to build them out; the tournament starts when they leave the garage; afterwards
   their own bot comes back, the copies leave the haul (a sold copy is paid back from the scrap) and prizes stay.
5. **The Mythic arena: ANSWERED (2026-11-28, more 2026-11-29).** A different skybox, larger tables, more elaborate maps: **closed mazes**,
   **larger but less frequent cover**, and **multi-level terrain shows up here first** ("if I could just land on a building that'd be
   cool": buildings you can jumpjet onto and fight from). **Built 2026-11-30:** the Mythic league (and the Grand Championship) is
   fought in the arena: `recipes::arena` (a closed maze at each table's outer end, open in two places toward the middle; buildings with a
   second tier, reached by stairs of 3 m steps or a jumpjet hop; one central building; three or four large shield walls), on two tables
   pushed together (`ARENA_TABLES`; the run's own table comes back after), in the arena room (a stadium at night: stands full of a
   crowd, light towers, two big screens, stars). Standing on things is new in the sim: walkable tops (`recipes::walkable`, the arena's
   buildings and steps only so far), a step up of 3.5 m, falling off edges.
6. **Friendly standings tables: ANSWERED (2026-11-28).** A side game between waves, started from the garage: meet criteria to earn
   opponents, who then scrimmage with you, to validate your build.

## Fighting styles (the user, 2026-11-25)
- The Grand five have their own archetypes over a role design: **Dan the barbarian** (brute+: warden design, 1.5x armour, close and relentless), **Hrothgar the wizard** (pyro design, a different element per mount, every other mount a fireball), **Evan the rogue** (assassin design, 1.3x speed, circles close, short accurate bursts; true stealth for enemies is not built), **Frank the wildcard** (warden design, the default all-rounder AI), **Joe the ranger** (the ranger role).
- Everyone has a **signature**: a deterministic per-character wobble (armour, damage, speed, fire interval, preferred range, strafe, aim, burst rhythm up to about a fifth either way), so two bots on one role differ. Real per-character designs replace it with P3.12.
