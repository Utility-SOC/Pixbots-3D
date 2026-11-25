# Championships (the user's design, 2026-11-25)

Written down as the user said it. Nothing here is built yet. What is still open is at the end; do not guess it (EXEC_PLAN rule 8).

## The design

**When and what.** A tournament comes up in the regular run **every 25 waves** and **does not advance the wave number** (wave 25 is fought, the tournament runs, the next wave is 26). It is a cutout from the wave run. Tournaments **continue after wave 150** (150 is just a reasonable bite-sized end for the first stretch; the story will continue past it too).

**Six leagues, by rarity.** The leagues are based on **component and tile rarity**. Reading: five rarity leagues (Common, Uncommon, Rare, Legendary, Mythic) and a sixth after the Mythic one, the champions' league, where **Frank, Dan, Evan and Hrothgar** appear (name of the sixth league: open).

**Who is in it.** The bracket is **all the named characters**: the people who exist in the cinematics and the character roster (Silas, Arthur and the rest: `docs/CAST.md`, `cast.rs`). That is about 25 competitors (the eight regulars Leo, Luna, Declan, Vance, Zane, Chloe, Sammy, Beatrice; Arthur, Grog, Rudy, Professor P., Maya, Jin, Rex; Silas; the six new ones: Cosplayer, Coach, Preppy hall monitor, Marching-band kid, Influencer, Tiny kid with a huge bot; and, in the champions' league only, Dan, Evan, Hrothgar and Frank), plus the player. Parents, inspectors, the Trainer and the radio are not competitors. G's Joe has no figure yet.

**Seeding.** By the results of the previous tournament: the winner fights the lowest loser of the previous tournament, and so on down the list. (The first tournament has no previous result: open.)

**A match.** A match is **a round, a "wave", of one named character against the player**. The player does **not** play every character every tournament, only the ones the bracket puts against them. **A match is decided by a kill** (the opponent's core destroyed): there are no lives inside a match (the 3-lives rule and the 3 s reboot do not apply); Arthur kills you once and that is the match, and one of your eliminations.

**The matches the player is not in** are decided **semi-randomly**, with one rule: **Arthur is always in the top half** (he buys all the best components and hex tiles, so he is always maxed out, the best of the league).

**The bracket: three brackets, triple elimination.**
- The **winners' bracket**, then the **losers' bracket**, then the **losers of the losers' bracket** (the "loser-loser" bracket).
- The losers' bracket **does not start until the first round of the winners' bracket (the overall bracket) has been played**, and the loser-loser bracket does not start until there are losers from the losers' bracket.
- **Triple elimination:** one defeat drops a competitor from the winners' bracket into the losers' bracket, a second into the loser-loser bracket, and a third is out. ("Bumped down" means into the losers' bracket.)
- **The winners of the losers' bracket and the loser-loser bracket can get back into the winners' bracket.**

**The board.** The player sees the bracket on a **board in the game's shop**.

**Prizes.** **Every place wins some prize, except the character or player who loses every match they are in.** The quality diminishes down the brackets:
- **Winners' bracket:** at least a **component**.
- **Losers' bracket:** a **tile of one rarity higher than the league** (a Common league pays an Uncommon tile).
- **Loser-loser bracket:** **one tile of the league's rarity** (a Common tourney pays a Common tile).
- **The tournament's grand prize (first place): a champion bodykit.** Champion kits are **cosmetic only**, and only the grand prize gives one (P3.10).
- The better the placement inside a bracket, the better the prize: the exact table is open.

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
1. **The sixth league's name**, and whether my reading is right (five rarity leagues, then the champions' league after Mythic).
2. **Frank:** he appears in the champions' league. Does he compete there as a fighter (and what of G's Joe), or is he the host?
3. **Which characters are in which league?** Does each stay in one league, or do they move up as their bots improve (Arthur is "maxed out for the league")?
4. **The first tournament's seeding** (there is no previous result).
5. **How big is a bracket,** and how many rounds does the player play in one tournament (the player's number of matches follows from the bracket, but is a bracket 8, 16, all 25)?
6. **The exact prize table by place** (how a better placement inside the winners' bracket pays: a better component rarity? a tile too?).
7. **Is the player's bot locked for the tournament or can they use the garage between matches?**
8. **A match's time limit** (a wave has none; a duel may need one).
9. **How a player enters a league** (their bot's rarity, or their choice), and whether the player must enter each tournament.
