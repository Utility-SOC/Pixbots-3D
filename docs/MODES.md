# Game modes and multiplayer (design notes; to discuss with you later, nothing built)

From your messages, to revisit together. Order of work if and when we get there: **LAN multiplayer first.**

## Modes
- **Wave survival** (what exists): the player on the table, waves spawn at the edge.
- **Co-op:** several players against the waves. LAN first (see below).
- **Dropship:** the player controls where the dropship lands; the enemy bots are already spawned on the map; the dropship arrives with a small shockwave (a knock, not a kill; telegraphed like Major Tom's landing). The choice of landing zone is the strategy (use the terrain classes: land behind cover, near a nest, on a ridge).
- **Carrier:** several drop pods land, and the player commands AI allies, who also help evolve the AI against multi-target enemies (the learning system sees allies' fights too, as in G: evolution rewards player and ally damage). Needs the War Room learning port (`docs/LEARNING_WARROOM.md`, stage C compositions) and the unit-composition editors.
- Other ideas to discuss: escort, hold-the-throne (objective), nest-clearing.

## LAN multiplayer first
- The sim is already built for it: fixed 60 Hz tick, commands as small quantised integers (23 bytes), a local transport (`transport.rs`) with the same path a network host would use, snapshots and a state hash for desync checks, and replays.
- A LAN host-authoritative model: the host runs the sim, clients send commands and receive snapshots; a state hash every second detects drift. No internet services, no accounts; discovery by broadcast on the local network.
- Out of scope for the first cut: internet play, matchmaking, anti-cheat.
- Privacy: LAN only means nothing leaves the local network.
- Major Tom's table jumps are off in multiplayer unless the host enables them (`docs/DIFFICULTY_AND_CAT.md`).

## Scrolling ads on the outer wall (later in the story)
Further into the story, the outer table wall carries scrolling LED ad boards like the boards at a pro football pitch: the seven makers' logos and slogans, then, as the arc advances, fine print and league notices ("STAY CHEERFUL", sponsor ownership percentages), a quiet story channel (act five and six, waves about 100 and up; `config/story/beats.json` `wall_ads`). Implementation sketch: a scrolling texture or a time-offset in the static scenery shader (kind 4) applied only to the board faces, so nothing is rebuilt per frame; text drawn from the stroke font into a strip once.
