# Outside playtests (P3.9)

How to run a session so the log tells you what you need. You run these; the player is not you.

## Before
- Build or unzip the game; copy nothing else. The player's data lives in `~/.local/share/pixbots3d` (Linux) or `%APPDATA%\pixbots3d` (Windows). Move any existing folder away so the player starts clean.
- Start it with **no switches**: `tools/play.sh` (or the desktop shortcut). The retail run is the default experience; do not turn on the testing flags.
- The session log is written automatically (`<data>/sessions/<unix time>.jsonl`). Crash reports go to `<data>/crash-*.txt`.

## What to say
Nothing. Say only: "Play for 30 to 45 minutes. Say aloud whatever you are thinking. I will not help." If they ask how something works, say "what would you try?". If they are stuck for two full minutes, note the moment and give one small hint.

## What to watch (write the time next to each)
1. How long until the first shot. (Target: 30 seconds from New Game.)
2. The first time they open the garage: what do they click first?
3. Do they find the energy flow, and do they understand that the packet travels in a line?
4. The first time they die and what killed them.
5. Do they notice cloaked enemies, the boss's tell, the jammer?
6. Do they leave the garage on their own, or wait to be told?

## Three questions afterwards
1. What was the best moment?
2. What confused or annoyed you most?
3. Would you play again tomorrow? What would you do first?

## Getting the log back
Ask for the newest file in `<data>/sessions/` and any `crash-*.txt`. Run `python3 tools/session_report.py <file>`: it prints the time spent in each screen, wave lengths, first contact, deaths and what killed them. Compare with the targets in `docs/EXEC_PLAN.md` section 2.

## After
Put the three answers and the report in `docs/playtests/<date>-<initials>.md`. Do not fix anything the same day; collect five sessions, then look for the same moment in three of them.
