# Long-term vision (the user, 2026-11-26)

Not current targets; they steer every design choice now.

## A shared AI that gets incredibly smart (about three years out)
> "In three years I want a central AI repo that will make 'Why Are You Doing This To Yourself' run an AI profile that has learned from every player
> willing to sync to the server... it should get incredibly smart. It should build incredibly sophisticated builds and tactics... like League of
> Legends periodically pushing out bots that act like pro players rather than generic bots... which will require behavioural and build evolution."

What this means for the work now:
- **Everything the AI learns is portable data,** versioned and separate from engine code: lessons about the player, squad and tactic genomes,
  doctrines, build designs (`learned.json`, the War Room export format). A profile can be merged, compared, exported and loaded.
- **Two kinds of evolution:** behaviour (what a bot does: ranges, targets, flanks, timing, squad tactics) and builds (what a bot is: the
  procedural designer must be able to design whole bots, parts, routing and elements, not only fill templates). Both need room to grow far past
  today's rules.
- **The sim stays deterministic and headless,** so profiles can play each other offline at speed (a league of AIs) and be scored on fitness
  without a person watching.
- **Opt-in and private by default:** nothing leaves the machine unless the player chooses to sync; the top difficulty is where the shared
  profile lives; every other difficulty uses the player's own War Room.
- **Fair, readable cleverness:** smart choices, never hidden stat cheats (research: players notice rubber-banding; show what was learned).

## Keep developing, the way No Man's Sky has
> "I want this game to keep developing in the way No Man's Sky has."

Years of free updates that add whole systems, not only content. What this means now:
- Data-driven and moddable (tables, figures, scenes, stages, mods), so new content is files.
- Saves and data carry versions with migrations (`savever.rs`, `runsave.rs`), so an update never breaks a player's game.
- Systems arrive behind switches and graduate to defaults; old switches are removed when settled.
- Room in the world for expansions: more acts past 150, new tables and makers, new modes (multiplayer after the first release).
