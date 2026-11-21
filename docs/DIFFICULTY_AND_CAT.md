# Difficulty tiers and Major Tom the cat (design note)

## What G has (read-only, `Pixbots-G/scripts/core/SaveManager.gd`)
Four tiers, named **Casual, Normal, Hard, "Why would you do this to yourself?"** (the exact string). Per tier: enemy HP growth per wave 1.08 / 1.14 / 1.20 / 1.25 (growth turns linear after wave 25), enemy count multiplier 0.7 / 1.0 / 1.3 / 1.6, extra lives 3 / 2 / 1 / 0, and the top tier keeps enemies **near-peers** of the player's actual build power. G's shop cat is a friendly luck event: 2% per wave from wave 2, trots to the player, sits, and a few seconds of petting give a 90-second buff and some scrap; enemies ignore it.

## Vibe
The top tier's name sets the voice of the whole game: affectionate, deadpan self-awareness. The game is honest that you chose this and cheers you on anyway. Rules for tone: dry, never mocking; the player is the hero of the joke. Frank's lines by tier (examples to refine, all skippable): Casual "Take your time. The cat's not in a hurry either." / Normal "Standard rules. Nobody's judging." / Hard "Sure. Okay. Bring snacks." / top tier "Last chance to pick the other button." and, on a loss, "You did choose this."

## Port into 3D (not built)
- A `Difficulty` enum in the sim with those four tiers; HP growth and count multiplier applied in the wave director; lives as a run counter; near-peer scaling needs the evolution system and telemetry (later; it is also the story's Trainer learning from you).
- Difficulty is picked on the garage start screen, shown in the HUD, and in the seed and replay header.

## Major Tom
Frank's cat is named **Major Tom** and wears a small **space suit** (everyone wears a bell; the cat's is a spacesuit, which is the strangest hint in the shop and gets no explanation). It is the shop's agent of chaos.
- **The jump.** Sometimes Major Tom jumps onto the table as a random event. A shadow circle telegraphs the landing for two seconds, then a thump shakes the camera, shoves bots and dice caught in the circle (a knock, not a kill), and bats loose terrain. Then he sits for about twenty seconds, tail swipes telegraphed by a moving shadow arc, and wanders off.
- **When (decided).** In the story from **wave 75** on, on every difficulty. The first jump coincides with the badge beat at wave 75 (the cat knocks the badge off the shelf, then jumps onto the table at the next wave that rolls the event). Difficulty changes how often and how rough: Casual gentle and rare, Normal moderate, Hard more often, "Why would you do this to yourself?" most often (numbers to tune; G's friendly cat is 2% per wave from wave 2). Before wave 75 he only appears as set dressing in the shop and a sticky note. **Multiplayer: off by default**, a host option enables it.
- **Reward.** Petting him (stand beside him for a few seconds) gives G's luck buff and some Scrap, so players are tempted to risk the chaos; the top tier makes him jump more often and the reward is slightly better. The vibe is "he chose you".
- **Determinism.** The event roll comes from a seeded `event` stream (G uses the same name), so replays agree; tail swipes and landing follow fixed timings.
- **Story.** The suit is a hint (hint level 1). Frank's wave-5 note keeps "Mind the cat". Reps and Quiet Detail visitors react to him in a flat, careful way.
- **Gimlet.** Telegraph everything: a cat hazard that kills unfairly turns charming into cruel. Never let him kill, only displace. Always give a safe spot. Keep the chaos readable on the HD 4000: one shadow circle, a few boxes.

## Built (2026-11-21)
`pixbots_sim::Difficulty` (G's four tiers with G's exact numbers: the wave-100 enemy hit point multipliers come out at about 47x, 300x, 1,500x and 5,200x, tested). Enemy counts follow the tier at once (Normal is today's wave sizes). Enemy hit points scale with the wave only up to a cap (`--hp-cap`, default 1 = off) because the player's own power cannot grow yet (no garage editor), and an uncapped Hard game would be unwinnable. Try: `--difficulty why --hp-cap 6`. Lives are defined (3, 2, 1, 0) but not enforced, and the HUD does not show the tier yet. The Major Tom event and near-peer scaling are still to do.
