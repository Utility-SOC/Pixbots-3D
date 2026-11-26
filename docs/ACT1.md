# Act one: Open for Business (waves 1 to 25)

Written overnight on 2026-11-26 without you, so every choice below is **my call** and marked as one; change any of them and say so. It is built from `config/story/beats.json` (act 1 is waves 1 to 25: the story already says so, which is why this is 25 waves and not the 15 in the plan), the wave-size curve, the enemy grading (wave 1 all Common; a full upgraded set by wave 10), the bosses (every tenth wave) and the first tournament (after wave 25).

## The shape
- **Waves 1 to 5: one enemy each.** Learn to shoot, to route, to walk. The new-game screen puts you on the table fast. Frank's first beat is at wave 5.
- **Waves 6 to 9: two enemies; the table gets lived in.** Zones (capture rings) from wave 2, vents from wave 5, oil and shells from wave 8 are already in the sim.
- **Wave 10: the first boss** ("the floor manager"): a small boss (Common parts, 1.4x tall), ring then charge, no support bots yet. A part drops. The story beat at 10 is Safe Hands (the parents).
- **Waves 11 to 19: three enemies, then the roster widens.** Cloaked assassins from wave 8 (already), then (with `--procedural-enemies`) the scout from 12, the brute from 14, the support from 16 and the jammer from 18: one new thing every second wave, introduced alone before it is mixed.
- **Wave 20: the second boss**, Uncommon parts, bigger. The paint shop opens (beat 20).
- **Waves 21 to 24: the table gets crowded** (four to six enemies), extraction at 25 as the exit.
- **Wave 25: the act door ("Closing Time"), and the first tournament** (Common League, sponsored by Farsight) right after it: 23 entrants, you in a three-bracket triple-elimination, your first champion kit as the prize.

## Which waves introduce what (my call)
| Waves | New | How it is taught |
|---|---|---|
| 1 | shoot, move, the garage | one Common enemy; the garage message says what you have |
| 2 | one upgraded component on an enemy | it just shows (a coloured part) |
| 5 | Frank's first scene; vents | the scene is the tutorial (`Opening Day`) |
| 8 | cloaked assassins; oil and shells | a toast the first time one decloaks |
| 10 | boss, first Common-grade part drop | the boss moves are told a second before they land |
| 12 | scout | fast and fragile, circles; the first enemy you must turn on |
| 14 | brute | wades in; shielded; teaches shields and focus fire |
| 16 | support | heals the others; teaches "kill the healer" |
| 18 | jammer | fouls your aim; a toast says so |
| 20 | boss two; the paint shop | the shop opens with a scene |
| 25 | the act door and the tournament | a full cinematic, then the board |

## Rewards
Waves give scrap and tiles as they do now. Bosses always shed a part of ordinary size and a few tiles (never their own huge grid). Wave 25 gives the tournament; its prizes are in `docs/CHAMPIONSHIPS.md` (kitted components now come prefilled).

## What I did not decide for you
- Whether the two small bosses at 10 and 20 should be hand-authored seeds (P4.2) instead of generated; I generate them.
- Whether the act should end with a boss at 25 as well; I made it a tournament because that is what you specified.
- The wave of each new role is a guess until the KPI bench says how hard they are (`--kpi-bench`).
