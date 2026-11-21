# Dice bots: the gambler archetype (design note, not built)

A bot style built on dice and slot machines, in the spirit of tabletop RPG rolls and the Final Fantasy gamblers (slot reels that decide an effect; a roll that might jackpot or fizzle). Proposed home: **Keeneye Sensing's deco side**, a casino-lounge look in brass and green felt, with the AWACS "pit boss" bot overseeing the table. Open to move to another maker.

## What it does
- **Dice fall onto the battlefield.** A dice launcher (a weapon mount) or a "roll" ability drops physical dice that bounce and settle on the table (sim entities with seeded rolls, so replays agree). Each die's face decides an effect on bots near it, the way a tabletop game hands out bonuses: d6 buffs (+1 to +6 as small percentages), a d20 with a crit on 20 and a fumble on 1, advantage and disadvantage (roll two, keep the better or worse). Effects last a few seconds and are bounded (for example at most plus or minus 25 percent), never an instant kill or an instant win.
- **Allies and enemies both feel it.** A die rolled near enemies can hurt them (a fumble for them), near allies it helps. Dice are readable, bright objects, so players see and can contest them (shoot a die to knock it off the field, or stand on it).
- **Slot reels.** A three-reel display on the bot's chest spins when its ability fires. Matching two gives a small bonus, three a jackpot (a big but bounded effect). A hold button locks one reel at the cost of a resource, so there is a decision, not just luck.

## Hex tile family (fits the existing hex game)
- **Dice Tray** (storage), **Reel** (processor: decides a multiplier from a roll), **Loaded Die** (skews the odds, which costs energy), **Cup** (router).
- Randomness stays at the bot level (dice and reels). The deterministic hex energy sim is not made random.

## Rules for fun
- Show the odds on a sticky note; no hidden numbers.
- Variance should create stories, not run-ending swings: bounded effects, a pity mechanic (a jackpot guaranteed after many misses, like the loot pity).
- Dice are low-poly props (a few boxes with pips), at most a handful alive at once, to protect the HD 4000 budget.
- Tied to the hobby list (`docs/HOBBY.md`): dice are a tabletop icon and the roll is visible, so luck feels fair.

## Needed first
The garage editor and a bot-level buff system (timed, bounded effects); sound for the rattle.
